//! Noisy circuit emulator: state-vector trajectories with relaxation, heating, fast and slow dephasing, gate and
//! readout errors taken from the predicted device. Independent of any chip description.
use crate::math::Rng;
use crate::modal::idle_error;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

pub const MAX_QUBITS: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "op")]
pub enum Op {
    /// Rotation about an axis in the equator at `axis` radians from x.
    R { q: usize, angle: f64, axis: f64 },
    Rz { q: usize, angle: f64 },
    H { q: usize },
    Cz { a: usize, b: usize },
    Cx { a: usize, b: usize },
    Rzz { a: usize, b: usize, angle: f64 },
    Swap { a: usize, b: usize },
    Measure { q: usize, c: usize },
    Reset { q: usize },
    Delay { q: usize, seconds: f64 },
    Barrier,
    /// X or Z on q when classical bit c is 1.
    If { c: usize, q: usize, z: bool },
}
impl Op {
    pub fn qubits(&self) -> Vec<usize> {
        match *self {
            Op::R { q, .. } | Op::Rz { q, .. } | Op::H { q } | Op::Measure { q, .. } | Op::Reset { q } | Op::Delay { q, .. } | Op::If { q, .. } => vec![q],
            Op::Cz { a, b } | Op::Cx { a, b } | Op::Rzz { a, b, .. } | Op::Swap { a, b } => vec![a, b],
            Op::Barrier => vec![],
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Program {
    pub qubits: usize,
    pub bits: usize,
    pub ops: Vec<Op>,
}

fn number(s: &str) -> Result<f64, String> {
    // sums and products of numbers and pi, left to right by precedence
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    fn sum(s: &str) -> Option<f64> {
        let mut depth = 0;
        for (i, c) in s.char_indices().rev() {
            match c {
                ')' => depth += 1,
                '(' => depth -= 1,
                '+' | '-' if depth == 0 && i > 0 && !matches!(s.as_bytes()[i - 1], b'*' | b'/' | b'e' | b'E' | b'+' | b'-') => {
                    let (a, b) = (sum(&s[..i])?, product(&s[i + 1..])?);
                    return Some(if c == '+' { a + b } else { a - b });
                }
                _ => {}
            }
        }
        product(s)
    }
    fn product(s: &str) -> Option<f64> {
        let mut depth = 0;
        for (i, c) in s.char_indices().rev() {
            match c {
                ')' => depth += 1,
                '(' => depth -= 1,
                '*' | '/' if depth == 0 => {
                    let (a, b) = (product(&s[..i])?, atom(&s[i + 1..])?);
                    return Some(if c == '*' { a * b } else { a / b });
                }
                _ => {}
            }
        }
        atom(s)
    }
    fn atom(s: &str) -> Option<f64> {
        if let Some(r) = s.strip_prefix('-') { return atom(r).map(|x| -x); }
        if s.starts_with('(') && s.ends_with(')') { return sum(&s[1..s.len() - 1]); }
        if s == "pi" || s == "π" { return Some(std::f64::consts::PI); }
        s.parse().ok()
    }
    sum(&s).filter(|x| x.is_finite()).ok_or_else(|| format!("'{s}' is not a number"))
}

/// Reads the common part of OpenQASM 2 and 3: one quantum and one classical register of any names, the standard gates,
/// measure, reset, barrier, delay and `if (c[k]==1) x q[j];`.
pub fn parse(text: &str) -> Result<Program, String> { parse_up_to(text, MAX_QUBITS) }
/// The same for programs that are read but not emulated, with another limit on the number of qubits.
pub fn parse_up_to(text: &str, limit: usize) -> Result<Program, String> {
    let mut p = Program { qubits: 0, bits: 0, ops: vec![] };
    let (mut qreg, mut creg) = (String::new(), String::new());
    let clean: String = text.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    let mut line = 1;
    for raw in clean.split(';') {
        let at = line + raw.len().saturating_sub(raw.trim_start().len()).min(raw.len()).min(raw.chars().take_while(|c| c.is_whitespace()).filter(|c| *c == '\n').count());
        line += raw.matches('\n').count();
        let s = raw.trim();
        if s.is_empty() || s.starts_with("OPENQASM") || s.starts_with("include") { continue; }
        let err = |m: String| format!("line {at}: {m}");
        let index = |s: &str| -> Option<(String, usize)> { let (n, r) = s.trim().split_once('[')?; Some((n.trim().to_string(), r.trim().strip_suffix(']')?.trim().parse().ok()?)) };
        if let Some(r) = s.strip_prefix("qreg ").or(s.strip_prefix("creg ")) {
            let (n, k) = index(r).ok_or_else(|| err(format!("cannot read '{s}'")))?;
            if s.starts_with('q') { if p.qubits > 0 { return Err(err("only one quantum register is supported".into())); } (qreg, p.qubits) = (n, k); } else { (creg, p.bits) = (n, k); }
            continue;
        }
        if let Some(r) = s.strip_prefix("qubit").or(s.strip_prefix("bit")) {
            let (k, n) = r.trim().strip_prefix('[').and_then(|r| r.split_once(']')).ok_or_else(|| err(format!("cannot read '{s}'")))?;
            let k = k.trim().parse().map_err(|_| err(format!("cannot read '{s}'")))?;
            if s.starts_with('q') { if p.qubits > 0 { return Err(err("only one quantum register is supported".into())); } (qreg, p.qubits) = (n.trim().into(), k); } else { (creg, p.bits) = (n.trim().into(), k); }
            continue;
        }
        if p.qubits == 0 { return Err(err("declare the qubits first, for example: qubit[2] q;".into())); }
        if p.qubits > limit { return Err(err(if limit == MAX_QUBITS { format!("the emulator holds up to {limit} qubits") } else { format!("at most {limit} qubits are supported here") })); }
        let n = p.qubits;
        let q = |s: &str| -> Result<Vec<usize>, String> {
            if s.trim() == qreg { return Ok((0..n).collect()); }
            match index(s) { Some((r, k)) if r == qreg && k < n => Ok(vec![k]), _ => Err(err(format!("'{}' is not a qubit of this program", s.trim()))) }
        };
        let bits = p.bits;
        let c = |s: &str| -> Result<Vec<usize>, String> {
            if s.trim() == creg { return Ok((0..bits).collect()); }
            match index(s) { Some((r, k)) if r == creg && k < bits => Ok(vec![k]), _ => Err(err(format!("'{}' is not a classical bit of this program", s.trim()))) }
        };
        if let Some(r) = s.strip_prefix("if") {
            let (cond, gate) = r.trim().strip_prefix('(').and_then(|r| r.split_once(')')).ok_or_else(|| err("expected: if (c[0]==1) x q[1];".into()))?;
            let (b, one) = cond.split_once("==").map(|(a, b)| (a, b.trim() == "1" || b.trim() == "true")).unwrap_or((cond, true));
            let (g, t) = gate.trim().split_once(' ').ok_or_else(|| err("expected: if (c[0]==1) x q[1];".into()))?;
            if !one || !["x", "z"].contains(&g) { return Err(err("conditions support ==1 with x or z".into())); }
            p.ops.push(Op::If { c: c(b)?[0], q: q(t)?[0], z: g == "z" });
            continue;
        }
        let measured = if let Some(r) = s.strip_prefix("measure ") { Some(r.split_once("->").ok_or_else(|| err("expected: measure q[0] -> c[0];".into()))?) } else { s.split_once('=').and_then(|(a, b)| Some((b.trim().strip_prefix("measure ")?, a))) };
        if let Some((a, b)) = measured {
            let (a, b) = (q(a)?, c(b)?);
            if a.len() > b.len() { return Err(err("there are fewer classical bits than measured qubits".into())); }
            p.ops.extend(a.into_iter().zip(b).map(|(q, c)| Op::Measure { q, c }));
            continue;
        }
        if s.starts_with("barrier") { p.ops.push(Op::Barrier); continue; }
        if let Some(r) = s.strip_prefix("delay") {
            let (t, r) = r.trim().strip_prefix('[').and_then(|r| r.split_once(']')).ok_or_else(|| err("expected: delay[100ns] q[0];".into()))?;
            let t = t.trim();
            let (v, k) = [("ns", 1e-9), ("us", 1e-6), ("µs", 1e-6), ("ms", 1e-3), ("s", 1.0)].iter().find_map(|(u, k)| Some((t.strip_suffix(u)?, *k))).ok_or_else(|| err("a delay needs a unit: ns, us, ms or s".into()))?;
            let seconds = number(v).map_err(err)? * k;
            if !(0.0..=100.0).contains(&seconds) { return Err(err("delays must be between 0 and 100 s".into())); }
            p.ops.extend(q(r)?.into_iter().map(|q| Op::Delay { q, seconds }));
            continue;
        }
        let split = s.find(|c: char| c.is_whitespace() || c == '(').ok_or_else(|| err(format!("cannot read '{s}'")))?;
        let (name, rest) = s.split_at(split);
        let (args, targets) = match rest.trim().strip_prefix('(') {
            Some(r) => { let mut d = 1; let e = r.char_indices().find(|(_, c)| { match c { '(' => d += 1, ')' => d -= 1, _ => {} } d == 0 }).ok_or_else(|| err("missing ')'".into()))?.0; (r[..e].split(',').map(number).collect::<Result<Vec<_>, _>>().map_err(err)?, &r[e + 1..]) }
            None => (vec![], rest),
        };
        let t: Vec<Vec<usize>> = targets.split(',').map(q).collect::<Result<_, _>>()?;
        let need = |k: usize, a: usize| if t.len() == k && args.len() == a { Ok(()) } else { Err(err(format!("{name} takes {k} qubit(s) and {a} angle(s)"))) };
        use std::f64::consts::PI;
        let half = PI / 2.0;
        let one = |f: &dyn Fn(usize) -> Vec<Op>| -> Vec<Op> { t[0].iter().flat_map(|q| f(*q)).collect() };
        let r = |q, angle, axis| Op::R { q, angle, axis };
        let z = |q, angle| Op::Rz { q, angle };
        let ops = match name {
            "id" => { need(1, 0)?; vec![] }
            "x" => { need(1, 0)?; one(&|q| vec![r(q, PI, 0.0)]) }
            "y" => { need(1, 0)?; one(&|q| vec![r(q, PI, half)]) }
            "sx" => { need(1, 0)?; one(&|q| vec![r(q, half, 0.0)]) }
            "h" => { need(1, 0)?; one(&|q| vec![Op::H { q }]) }
            "z" => { need(1, 0)?; one(&|q| vec![z(q, PI)]) }
            "s" => { need(1, 0)?; one(&|q| vec![z(q, half)]) }
            "sdg" => { need(1, 0)?; one(&|q| vec![z(q, -half)]) }
            "t" => { need(1, 0)?; one(&|q| vec![z(q, PI / 4.0)]) }
            "tdg" => { need(1, 0)?; one(&|q| vec![z(q, -PI / 4.0)]) }
            "rx" => { need(1, 1)?; one(&|q| vec![r(q, args[0], 0.0)]) }
            "ry" => { need(1, 1)?; one(&|q| vec![r(q, args[0], half)]) }
            "rz" | "p" | "u1" => { need(1, 1)?; one(&|q| vec![z(q, args[0])]) }
            "u" | "u3" | "U" => { need(1, 3)?; one(&|q| vec![z(q, args[2]), r(q, args[0], half), z(q, args[1])]) }
            "reset" => { need(1, 0)?; one(&|q| vec![Op::Reset { q }]) }
            "cx" | "CX" | "cz" | "swap" | "rzz" | "cp" | "cy" => {
                need(2, matches!(name, "rzz" | "cp") as usize)?;
                let (a, b) = (t[0][0], t[1][0]);
                if t[0].len() > 1 || t[1].len() > 1 || a == b { return Err(err(format!("{name} needs two different qubits"))); }
                match name {
                    "cz" => vec![Op::Cz { a, b }],
                    "swap" => vec![Op::Swap { a, b }],
                    "rzz" => vec![Op::Rzz { a, b, angle: args[0] }],
                    "cp" => vec![z(a, args[0] / 2.0), z(b, args[0] / 2.0), Op::Rzz { a, b, angle: -args[0] / 2.0 }],
                    "cy" => vec![z(b, -half), Op::Cx { a, b }, z(b, half)],
                    _ => vec![Op::Cx { a, b }],
                }
            }
            _ => return Err(err(format!("unknown instruction '{name}'"))),
        };
        p.ops.extend(ops);
        if p.ops.len() > 5000 { return Err("the program is longer than 5000 operations".into()); }
    }
    if p.qubits == 0 { return Err("the program has no qubits".into()); }
    Ok(p)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct QubitNoise {
    pub t1: f64,
    pub t2: f64,
    pub t2_star: f64,
    /// Excited population at rest.
    pub p1: f64,
    pub gate1_s: f64,
    pub gate1_error: f64,
    pub readout_s: f64,
    pub readout_error: f64,
    /// Population of |1> after preparation.
    pub reset_error: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PairNoise { pub seconds: f64, pub error: f64 }
#[derive(Debug, Clone)]
pub struct Noise {
    pub qubits: Vec<QubitNoise>,
    /// Two-qubit gate data by (smaller, larger) index; pairs that are missing cannot interact directly.
    pub pairs: std::collections::BTreeMap<(usize, usize), PairNoise>,
}
/// Which kinds of error to include, for finding out what matters.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Switches { pub relaxation: bool, pub dephasing: bool, pub gates: bool, pub readout: bool, pub preparation: bool }
impl Default for Switches { fn default() -> Self { Switches { relaxation: true, dephasing: true, gates: true, readout: true, preparation: true } } }

type Cx = [f64; 2];
#[derive(Clone)]
pub struct State { pub n: usize, pub a: Vec<Cx> }
impl State {
    pub fn zero(n: usize) -> State { let mut a = vec![[0.0; 2]; 1 << n]; a[0] = [1.0, 0.0]; State { n, a } }
    fn pairs(&mut self, q: usize, mut f: impl FnMut(&mut Cx, &mut Cx)) {
        let s = 1 << q;
        for block in self.a.chunks_mut(2 * s) {
            let (lo, hi) = block.split_at_mut(s);
            for (x, y) in lo.iter_mut().zip(hi) { f(x, y); }
        }
    }
    pub fn rot(&mut self, q: usize, angle: f64, axis: f64) {
        let (c, s) = ((angle / 2.0).cos(), (angle / 2.0).sin());
        let (ca, sa) = (axis.cos(), axis.sin());
        // off-diagonal elements -i s e^{-+ i axis}
        let (u, w) = ([-s * sa, -s * ca], [s * sa, -s * ca]);
        self.pairs(q, |x, y| {
            let (p, r) = (*x, *y);
            *x = [c * p[0] + u[0] * r[0] - u[1] * r[1], c * p[1] + u[0] * r[1] + u[1] * r[0]];
            *y = [c * r[0] + w[0] * p[0] - w[1] * p[1], c * r[1] + w[0] * p[1] + w[1] * p[0]];
        });
    }
    pub fn rz(&mut self, q: usize, angle: f64) {
        let (c, s) = ((angle / 2.0).cos(), (angle / 2.0).sin());
        self.pairs(q, |x, y| { *x = [c * x[0] + s * x[1], c * x[1] - s * x[0]]; *y = [c * y[0] - s * y[1], c * y[1] + s * y[0]]; });
    }
    fn h(&mut self, q: usize) {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        self.pairs(q, |x, y| { let (p, r) = (*x, *y); *x = [k * (p[0] + r[0]), k * (p[1] + r[1])]; *y = [k * (p[0] - r[0]), k * (p[1] - r[1])]; });
    }
    fn x(&mut self, q: usize) { self.pairs(q, std::mem::swap); }
    fn z(&mut self, q: usize) { self.pairs(q, |_, y| *y = [-y[0], -y[1]]); }
    pub fn p1(&self, q: usize) -> f64 { let s = 1 << q; self.a.chunks(2 * s).map(|b| b[s..].iter().map(|v| v[0] * v[0] + v[1] * v[1]).sum::<f64>()).sum() }
    pub fn apply(&mut self, o: &Op) {
        match *o {
            Op::R { q, angle, axis } => self.rot(q, angle, axis),
            Op::Rz { q, angle } => self.rz(q, angle),
            Op::H { q } => self.h(q),
            Op::Cz { a, b } => { let m = 1 << a | 1 << b; for (i, v) in self.a.iter_mut().enumerate() { if i & m == m { *v = [-v[0], -v[1]]; } } }
            Op::Cx { a, b } => { let (c, t) = (1 << a, 1 << b); for i in 0..self.a.len() { if i & c != 0 && i & t == 0 { self.a.swap(i, i | t); } } }
            Op::Rzz { a, b, angle } => { let (c, s) = ((angle / 2.0).cos(), (angle / 2.0).sin()); for (i, v) in self.a.iter_mut().enumerate() { let s = if (i >> a ^ i >> b) & 1 == 0 { -s } else { s }; *v = [c * v[0] - s * v[1], c * v[1] + s * v[0]]; } }
            Op::Swap { a, b } => { for i in 0..self.a.len() { if i >> a & 1 == 1 && i >> b & 1 == 0 { self.a.swap(i, i ^ (1 << a) ^ (1 << b)); } } }
            _ => {}
        }
    }
    fn project(&mut self, q: usize, one: bool, p: f64) {
        let k = 1.0 / p.max(1e-300).sqrt();
        self.pairs(q, |x, y| { let (z, s) = if one { (x, y) } else { (y, x) }; *z = [0.0; 2]; *s = [s[0] * k, s[1] * k]; });
    }
    /// Expectation of X, Y and Z.
    pub fn bloch(&self, q: usize) -> [f64; 3] {
        let s = 1 << q;
        let mut b = [0.0; 3];
        for c in self.a.chunks(2 * s) { for (u, v) in c[..s].iter().zip(&c[s..]) { b[0] += 2.0 * (u[0] * v[0] + u[1] * v[1]); b[1] += 2.0 * (u[0] * v[1] - u[1] * v[0]); b[2] += u[0] * u[0] + u[1] * u[1] - v[0] * v[0] - v[1] * v[1]; } }
        b
    }
}

struct Run<'a> { s: State, rng: Rng, noise: &'a Noise, on: Switches, slow: Vec<f64>, clock: Vec<f64> }
impl Run<'_> {
    /// Let qubit q evolve freely until time t.
    fn idle(&mut self, q: usize, t: f64) {
        let dt = t - self.clock[q];
        self.clock[q] = t;
        if dt <= 0.0 { return; }
        let n = &self.noise.qubits[q];
        if self.on.dephasing {
            if self.slow[q] != 0.0 { let a = self.slow[q] * dt; self.s.rz(q, a); }
            let fast = (1.0 / n.t2 - 0.5 / n.t1).max(0.0);
            if self.rng.uniform() < 0.5 * (1.0 - (-dt * fast).exp()) { self.s.z(q); }
        }
        if self.on.relaxation {
            let g = 1.0 - (-dt / n.t1).exp();
            // one trajectory step of the generalised amplitude damping channel
            let up = self.rng.uniform() < n.p1;
            let p1 = self.s.p1(q);
            let from = if up { 1.0 - p1 } else { p1 };
            if self.rng.uniform() < g * from {
                self.s.project(q, !up, from);
                self.s.x(q);
            } else {
                let (k, m) = ((1.0 - g).sqrt(), 1.0 / (1.0 - g * from).max(1e-300).sqrt());
                self.s.pairs(q, |x, y| { let (d, e) = if up { (x, y) } else { (y, x) }; *d = [d[0] * k * m, d[1] * k * m]; *e = [e[0] * m, e[1] * m]; });
            }
        }
    }
    fn depolarise(&mut self, qs: &[usize], error: f64) {
        // average infidelity e of an n-qubit depolarising channel means a random Pauli with probability e (d+1)/d
        let d = (1 << qs.len()) as f64;
        if !self.on.gates || self.rng.uniform() >= error * (d + 1.0) / d { return; }
        let k = 1 + (self.rng.uniform() * (d * d - 1.0)) as usize;
        for (i, q) in qs.iter().enumerate() {
            match k >> (2 * i) & 3 { 1 => self.s.x(*q), 2 => { self.s.x(*q); self.s.z(*q); } 3 => self.s.z(*q), _ => {} }
        }
    }
    fn measure(&mut self, q: usize) -> bool {
        let p = self.s.p1(q);
        let one = self.rng.uniform() < p;
        self.s.project(q, one, if one { p } else { 1.0 - p });
        one
    }
}
/// Independent random streams for every shot. The generator walks along its state in equal steps, so neighbouring seeds
/// must be scattered first.
fn stream(seed: u64, shot: u64) -> Rng { Rng((Rng(seed ^ (shot + 1) << 20).uniform() * 2f64.powi(53)) as u64 ^ shot << 53) }
/// Slow frequency offsets of one shot, rad/s, that give the free coherence time on top of the echo time.
fn offsets(noise: &Noise, n: usize, rng: &mut Rng) -> Vec<f64> {
    noise.qubits.iter().take(n).map(|q| {
        let rate = 1.0 / q.t2_star - 1.0 / q.t2;
        if rate > 1e-9 / q.t2 { rng.normal() * 2f64.sqrt() * rate } else { 0.0 }
    }).collect()
}
fn pair(q: &[usize], noise: &Noise) -> Option<PairNoise> { noise.pairs.get(&(q[0].min(q[1]), q[0].max(q[1]))).copied() }
fn duration(o: &Op, noise: &Noise) -> f64 {
    let q = o.qubits();
    match *o {
        Op::Rz { .. } | Op::Barrier => 0.0,
        Op::R { .. } | Op::H { .. } | Op::If { .. } => noise.qubits[q[0]].gate1_s,
        Op::Measure { .. } | Op::Reset { .. } => noise.qubits[q[0]].readout_s,
        Op::Delay { seconds, .. } => seconds,
        _ => pair(&q, noise).map_or(0.0, |x| x.seconds) * if matches!(o, Op::Swap { .. }) { 3.0 } else { 1.0 },
    }
}
/// Error beyond decoherence. Reported gate errors already contain the decoherence during the gate, which the trajectory
/// adds by itself.
fn extra(o: &Op, noise: &Noise) -> f64 {
    let q = o.qubits();
    let low = |f: fn(&QubitNoise) -> f64| q.iter().map(|q| f(&noise.qubits[*q])).fold(f64::MAX, f64::min);
    let e = match o {
        Op::R { .. } | Op::H { .. } | Op::If { .. } => noise.qubits[q[0]].gate1_error,
        Op::Cz { .. } | Op::Cx { .. } | Op::Rzz { .. } | Op::Swap { .. } => pair(&q, noise).map_or(0.0, |p| p.error) * if matches!(o, Op::Swap { .. }) { 3.0 } else { 1.0 },
        _ => return 0.0,
    };
    (e - idle_error(duration(o, noise), low(|x| x.t1), low(|x| x.t2), q.len() as u32)).max(0.0)
}
/// One run of the device that is played step by step, for controllers that decide while it runs.
pub struct Live<'a>(Run<'a>);
impl<'a> Live<'a> {
    pub fn new(noise: &'a Noise, n: usize, seed: u64) -> Live<'a> {
        let mut rng = stream(seed, 0);
        let slow = offsets(noise, n, &mut rng);
        let mut r = Run { s: State::zero(n), rng, noise, on: Switches::default(), slow, clock: vec![0.0; n] };
        for q in 0..n { if r.rng.uniform() < noise.qubits[q].reset_error { r.s.x(q); } }
        Live(r)
    }
    /// Plays an operation at time `start` and returns how long it takes.
    pub fn play(&mut self, o: &Op, start: f64) -> Result<f64, String> {
        let (r, q) = (&mut self.0, o.qubits());
        if q.len() == 2 && pair(&q, r.noise).is_none() { return Err(format!("qubits {} and {} are not connected", q[0], q[1])); }
        let d = duration(o, r.noise);
        q.iter().for_each(|q| r.idle(*q, start + d / 2.0));
        if let Op::Reset { q } = *o {
            if r.measure(q) { r.s.x(q); }
            if r.rng.uniform() < r.noise.qubits[q].reset_error { r.s.x(q); }
            r.clock[q] = start + d;
        } else {
            r.s.apply(o);
            r.depolarise(&q, extra(o, r.noise));
        }
        q.iter().for_each(|q| r.idle(*q, start + d));
        Ok(d)
    }
    pub fn measure(&mut self, q: usize, start: f64) -> (bool, f64) {
        let r = &mut self.0;
        let d = r.noise.qubits[q].readout_s;
        r.idle(q, start);
        let mut one = r.measure(q);
        if r.rng.uniform() < r.noise.qubits[q].readout_error { one = !one; }
        r.clock[q] = start + d;
        (one, d)
    }
}
/// Start time of every operation when each begins as soon as its qubits are free, and the total time.
pub fn schedule(p: &Program, noise: &Noise) -> (Vec<(f64, f64)>, f64) {
    let mut free = vec![0.0f64; p.qubits];
    let mut bit = vec![0.0f64; p.bits];
    let mut out = vec![];
    for o in &p.ops {
        let q = o.qubits();
        if q.is_empty() { let m = free.iter().cloned().fold(0.0, f64::max); free.iter_mut().for_each(|x| *x = m); out.push((m, 0.0)); continue; }
        let mut t = q.iter().map(|q| free[*q]).fold(0.0, f64::max);
        if let Op::If { c, .. } = *o { t = t.max(bit[c]); }
        let d = duration(o, noise);
        q.iter().for_each(|q| free[*q] = t + d);
        if let Op::Measure { c, .. } = *o { bit[c] = t + d; }
        out.push((t, d));
    }
    (out, free.iter().cloned().fold(0.0, f64::max))
}

/// Average state of every qubit after one step, as Bloch vectors.
#[derive(Debug, Clone, Serialize)]
pub struct Frame { pub time_s: f64, pub what: String, pub bloch: Vec<[f64; 3]>, pub ideal: Vec<[f64; 3]> }
fn name(o: &Op) -> String {
    let deg = |a: f64| format!("{:.0}°", a.to_degrees());
    match *o {
        Op::R { q, angle, axis } => format!("rotate q{q} by {} about {}", deg(angle), if axis.abs() < 1e-9 { "x".into() } else if (axis - std::f64::consts::FRAC_PI_2).abs() < 1e-9 { "y".into() } else { deg(axis) }),
        Op::Rz { q, angle } => format!("phase q{q} by {}", deg(angle)),
        Op::H { q } => format!("h q{q}"),
        Op::Cz { a, b } => format!("cz q{a}, q{b}"),
        Op::Cx { a, b } => format!("cx q{a}, q{b}"),
        Op::Rzz { a, b, angle } => format!("rzz q{a}, q{b} by {}", deg(angle)),
        Op::Swap { a, b } => format!("swap q{a}, q{b}"),
        Op::Measure { q, .. } => format!("measure q{q}"),
        Op::Reset { q } => format!("reset q{q}"),
        Op::Delay { q, .. } => format!("wait q{q}"),
        Op::Barrier => "barrier".into(),
        Op::If { q, z, .. } => format!("if: {} q{q}", if z { "z" } else { "x" }),
    }
}
/// The run step by step up to the first measurement: each frame averages `shots` runs of the program cut off there.
pub fn frames(p: &Program, noise: &Noise, on: Switches, shots: usize, seed: u64) -> Result<Vec<Frame>, String> {
    let end = p.ops.iter().position(|o| matches!(o, Op::Measure { .. })).unwrap_or(p.ops.len()).min(80);
    let mut out = vec![];
    for k in 0..=end {
        if k > 0 && matches!(p.ops[k - 1], Op::Barrier) { continue; }
        let part = Program { ops: p.ops[..k].to_vec(), ..p.clone() };
        let r = run(&part, noise, on, shots, seed)?;
        out.push(Frame { time_s: r.seconds, what: if k == 0 { "start".into() } else { name(&p.ops[k - 1]) }, bloch: r.bloch, ideal: r.bloch_ideal });
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub shots: usize,
    /// Bit string (highest bit first) and how often it came up.
    pub counts: Vec<(String, usize)>,
    /// Probabilities without noise, for programs without mid-circuit decisions.
    pub ideal: Option<Vec<(String, f64)>>,
    /// Classical (Hellinger) fidelity between the two.
    pub fidelity: Option<f64>,
    pub seconds: f64,
    /// Average Bloch vector of every qubit just before the first measurement: with noise, and without.
    pub bloch: Vec<[f64; 3]>,
    pub bloch_ideal: Vec<[f64; 3]>,
    /// Expected error events per run from each source.
    pub budget: Vec<(&'static str, f64)>,
    pub gates1: usize,
    pub gates2: usize,
}

fn label(k: usize, bits: usize) -> String { (0..bits).rev().map(|i| if k >> i & 1 == 1 { '1' } else { '0' }).collect() }

pub fn run(p: &Program, noise: &Noise, on: Switches, shots: usize, seed: u64) -> Result<Outcome, String> {
    for o in &p.ops {
        if let [a, b] = o.qubits()[..] { if !noise.pairs.contains_key(&(a.min(b), a.max(b))) { return Err(format!("qubits {a} and {b} are not connected")); } }
    }
    let (times, total) = schedule(p, noise);
    let first = p.ops.iter().position(|o| matches!(o, Op::Measure { .. })).unwrap_or(p.ops.len());
    let extra: Vec<f64> = p.ops.iter().map(|o| extra(o, noise)).collect();
    let work: Vec<(std::collections::HashMap<usize, usize>, Vec<[f64; 3]>)> = (0..shots).into_par_iter().chunks(64).map(|chunk| {
        let mut counts = std::collections::HashMap::new();
        let mut bloch = vec![[0.0; 3]; p.qubits];
        for shot in chunk {
            let mut rng = stream(seed, shot as u64);
            let slow = offsets(noise, p.qubits, &mut rng);
            let mut r = Run { s: State::zero(p.qubits), rng, noise, on, slow, clock: vec![0.0; p.qubits] };
            if on.preparation { for q in 0..p.qubits { if r.rng.uniform() < noise.qubits[q].reset_error { r.s.x(q); } } }
            let mut bits = 0usize;
            let snap = |r: &mut Run, bloch: &mut Vec<[f64; 3]>| for (q, b) in bloch.iter_mut().enumerate() { let v = r.s.bloch(q); for k in 0..3 { b[k] += v[k]; } };
            for (i, (o, (t, d))) in p.ops.iter().zip(&times).enumerate() {
                if i == first { snap(&mut r, &mut bloch); }
                let q = o.qubits();
                // half the gate time before and half after the ideal operation; a measurement samples the state at its
                // start, because the readout error already contains the decay during the readout
                let to = if matches!(o, Op::Measure { .. } | Op::Reset { .. }) { *t } else { t + d / 2.0 };
                q.iter().for_each(|q| r.idle(*q, to));
                match *o {
                    Op::Measure { q, c } => {
                        let mut one = r.measure(q);
                        if on.readout && r.rng.uniform() < noise.qubits[q].readout_error { one = !one; }
                        bits = bits & !(1 << c) | (one as usize) << c;
                        r.clock[q] = t + d;
                    }
                    Op::Reset { q } => {
                        if r.measure(q) { r.s.x(q); }
                        if on.preparation && r.rng.uniform() < noise.qubits[q].reset_error { r.s.x(q); }
                        r.clock[q] = t + d;
                    }
                    Op::If { c, q, z } => if bits >> c & 1 == 1 { if z { r.s.z(q) } else { r.s.x(q) } r.depolarise(&[q], extra[i]); },
                    _ => { r.s.apply(o); if extra[i] > 0.0 { r.depolarise(&q, extra[i]); } }
                }
                q.iter().for_each(|q| r.idle(*q, t + d));
            }
            if first == p.ops.len() { for q in 0..p.qubits { r.idle(q, total); } snap(&mut r, &mut bloch); }
            *counts.entry(bits).or_insert(0usize) += 1;
        }
        (counts, bloch)
    }).collect();
    let mut counts: std::collections::BTreeMap<usize, usize> = Default::default();
    let mut bloch = vec![[0.0; 3]; p.qubits];
    for (c, b) in work {
        c.into_iter().for_each(|(k, v)| *counts.entry(k).or_default() += v);
        for (x, y) in bloch.iter_mut().zip(b) { for k in 0..3 { x[k] += y[k] / shots as f64; } }
    }
    // without noise
    let mut s = State::zero(p.qubits);
    p.ops[..first].iter().for_each(|o| s.apply(o));
    let bloch_ideal = (0..p.qubits).map(|q| s.bloch(q)).collect();
    let plain = !p.ops.iter().any(|o| matches!(o, Op::Reset { .. } | Op::If { .. })) && first < p.ops.len() && p.ops[first..].iter().all(|o| matches!(o, Op::Measure { .. } | Op::Barrier));
    let (mut ideal, mut fidelity) = (None, None);
    if plain {
        let map: Vec<(usize, usize)> = p.ops[first..].iter().filter_map(|o| if let Op::Measure { q, c } = o { Some((*q, *c)) } else { None }).collect();
        let mut out: std::collections::BTreeMap<usize, f64> = Default::default();
        for (i, a) in s.a.iter().enumerate() {
            let w = a[0] * a[0] + a[1] * a[1];
            if w > 1e-12 { *out.entry(map.iter().fold(0, |k, (q, c)| k | (i >> q & 1) << c)).or_default() += w; }
        }
        let overlap: f64 = out.iter().map(|(k, w)| (w * *counts.get(k).unwrap_or(&0) as f64 / shots as f64).sqrt()).sum();
        fidelity = Some(overlap * overlap);
        let mut v: Vec<(usize, f64)> = out.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(256);
        ideal = Some(v.into_iter().map(|(k, w)| (label(k, p.bits), w)).collect());
    }
    // expected number of errors, source by source
    let count = |f: &dyn Fn(&Op) -> bool| p.ops.iter().filter(|o| f(o)).count();
    let sum = |two: bool| p.ops.iter().filter(|o| if two { o.qubits().len() == 2 } else { matches!(o, Op::R { .. } | Op::H { .. } | Op::If { .. }) }).map(|o| { let q = o.qubits(); if two { noise.pairs[&(q[0].min(q[1]), q[0].max(q[1]))].error * if matches!(o, Op::Swap { .. }) { 3.0 } else { 1.0 } } else { noise.qubits[q[0]].gate1_error } }).sum::<f64>();
    let mut busy = vec![0.0; p.qubits];
    let mut end = vec![0.0f64; p.qubits];
    for (o, (t, d)) in p.ops.iter().zip(&times) { for q in o.qubits() { end[q] = end[q].max(t + d); if !matches!(o, Op::Delay { .. }) { busy[q] += d; } } }
    let idle: f64 = (0..p.qubits).filter(|q| end[*q] > 0.0).map(|q| idle_error((end[q] - busy[q]).max(0.0), noise.qubits[q].t1, noise.qubits[q].t2, 1)).sum();
    let budget = vec![
        ("Two-qubit gates", sum(true)), ("Single-qubit gates", sum(false)), ("Waiting", idle),
        ("Readout", p.ops.iter().filter_map(|o| if let Op::Measure { q, .. } = o { Some(noise.qubits[*q].readout_error) } else { None }).sum()),
        ("Preparation", (0..p.qubits).filter(|q| end[*q] > 0.0).map(|q| noise.qubits[q].reset_error).sum()),
    ];
    let mut counts: Vec<(usize, usize)> = counts.into_iter().collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    counts.truncate(256);
    Ok(Outcome { shots, counts: counts.into_iter().map(|(k, v)| (label(k, p.bits), v)).collect(), ideal, fidelity, seconds: total, bloch, bloch_ideal, budget, gates1: count(&|o| matches!(o, Op::R { .. } | Op::H { .. })), gates2: count(&|o| o.qubits().len() == 2) })
}

/// Insert swaps so that every two-qubit gate acts on connected qubits. The start is qubit i on place i.
pub fn route(p: &Program, near: &[Vec<usize>]) -> Result<(Program, usize), String> {
    let n = near.len();
    let mut place: Vec<usize> = (0..n).collect();
    let mut out = vec![];
    let mut swaps = 0;
    for o in &p.ops {
        if let [a, b] = o.qubits()[..] {
            // shortest path between the two places
            let (s, e) = (place[a], place[b]);
            let mut from = vec![usize::MAX; n];
            from[s] = s;
            let mut q = std::collections::VecDeque::from([s]);
            while let Some(u) = q.pop_front() { for &v in &near[u] { if from[v] == usize::MAX { from[v] = u; q.push_back(v); } } }
            if from[e] == usize::MAX { return Err(format!("qubits {a} and {b} cannot reach each other on this chip")); }
            let mut path = vec![e];
            while *path.last().unwrap() != s { path.push(from[*path.last().unwrap()]); }
            path.reverse();
            for w in path[..path.len() - 1].windows(2) {
                out.push(Op::Swap { a: w[0], b: w[1] });
                swaps += 1;
                for x in place.iter_mut() { if *x == w[0] { *x = w[1]; } else if *x == w[1] { *x = w[0]; } }
            }
        }
        let m = |q: usize| place[q];
        out.push(match *o {
            Op::R { q, angle, axis } => Op::R { q: m(q), angle, axis }, Op::Rz { q, angle } => Op::Rz { q: m(q), angle }, Op::H { q } => Op::H { q: m(q) },
            Op::Cz { a, b } => Op::Cz { a: m(a), b: m(b) }, Op::Cx { a, b } => Op::Cx { a: m(a), b: m(b) }, Op::Rzz { a, b, angle } => Op::Rzz { a: m(a), b: m(b), angle }, Op::Swap { a, b } => Op::Swap { a: m(a), b: m(b) },
            Op::Measure { q, c } => Op::Measure { q: m(q), c }, Op::Reset { q } => Op::Reset { q: m(q) }, Op::Delay { q, seconds } => Op::Delay { q: m(q), seconds }, Op::If { c, q, z } => Op::If { c, q: m(q), z }, Op::Barrier => Op::Barrier,
        });
    }
    Ok((Program { qubits: n.max(p.qubits), bits: p.bits, ops: out }, swaps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;
    fn q(t1: f64, t2: f64) -> QubitNoise { QubitNoise { t1, t2, t2_star: t2, p1: 0.0, gate1_s: 0.0, gate1_error: 0.0, readout_s: 0.0, readout_error: 0.0, reset_error: 0.0 } }
    fn noise(n: usize, x: QubitNoise) -> Noise { Noise { qubits: vec![x; n], pairs: (0..n).flat_map(|a| (a + 1..n).map(move |b| ((a, b), PairNoise { seconds: 0.0, error: 0.0 }))).collect() } }
    fn ones(o: &Outcome) -> f64 { o.counts.iter().filter(|c| c.0 == "1").map(|c| c.1).sum::<usize>() as f64 / o.shots as f64 }
    #[test]
    fn reads_programs() {
        let p = parse("OPENQASM 3;\ninclude \"stdgates.inc\";\nqubit[3] q; bit[3] c;\nh q[0]; cx q[0],q[1]; rz(-pi/2 + 2*(0.5)) q[2]; // note\nu(pi/2,0,pi) q[2];\nbarrier q;\nc = measure q;").unwrap();
        assert_eq!((p.qubits, p.bits, p.ops.len()), (3, 3, 10));
        assert_eq!(p.ops[2], Op::Rz { q: 2, angle: -PI / 2.0 + 1.0 });
        assert_eq!(parse("qreg q[2]; creg c[2]; x q; measure q[1] -> c[0];").unwrap().ops.len(), 3);
        for (bad, says) in [("x q[0];", "declare"), ("qubit[2] q; foo q[0];", "unknown"), ("qubit[2] q;\n\ncx q[0],q[0];", "line 3"), ("qubit[2] q; x q[5];", "not a qubit"), ("qubit[40] q; x q[0];", "up to 14"), ("qubit[1] q; rx(a) q[0];", "not a number")] {
            let e = parse(bad).unwrap_err();
            assert!(e.contains(says), "{bad}: {e}");
        }
    }
    #[test]
    fn ideal_states() {
        let p = parse("qubit[3] q; bit[3] c; h q[0]; cx q[0],q[1]; cx q[1],q[2]; c = measure q;").unwrap();
        let o = run(&p, &noise(3, q(1e9, 1e9)), Switches::default(), 4000, 1).unwrap();
        assert_eq!(o.counts.len(), 2);
        assert!(o.fidelity.unwrap() > 0.999 && o.ideal.unwrap().iter().all(|x| (x.1 - 0.5).abs() < 1e-12));
        // teleport a rotated state with feed-forward
        let p = parse("qubit[3] q; bit[3] c; ry(1.0) q[0]; h q[1]; cx q[1],q[2]; cx q[0],q[1]; h q[0]; measure q[0]->c[0]; measure q[1]->c[1]; if (c[1]==1) x q[2]; if (c[0]==1) z q[2]; ry(-1.0) q[2]; measure q[2]->c[2];").unwrap();
        let o = run(&p, &noise(3, q(1e9, 1e9)), Switches::default(), 1000, 3).unwrap();
        assert!(o.counts.iter().all(|c| c.0.starts_with('0')), "{:?}", o.counts);
    }
    #[test]
    fn decay_curves_follow_their_time_constants() {
        let n = noise(1, q(50e-6, 40e-6));
        let t1 = ones(&run(&parse("qubit[1] q; bit[1] c; x q[0]; delay[50us] q[0]; c = measure q;").unwrap(), &n, Switches::default(), 40_000, 5).unwrap());
        assert!((t1 - (-1f64).exp()).abs() < 0.01, "{t1}");
        let ramsey = "qubit[1] q; bit[1] c; h q[0]; delay[40us] q[0]; h q[0]; c = measure q;";
        let t2 = ones(&run(&parse(ramsey).unwrap(), &n, Switches::default(), 40_000, 6).unwrap());
        assert!((t2 - 0.5 * (1.0 - (-1f64).exp())).abs() < 0.01, "{t2}");
        // slow noise is undone by an echo
        let mut s = n.clone();
        s.qubits[0].t2_star = 10e-6;
        let free = ones(&run(&parse(ramsey).unwrap(), &s, Switches::default(), 40_000, 7).unwrap());
        let echo = ones(&run(&parse("qubit[1] q; bit[1] c; h q[0]; delay[20us] q[0]; x q[0]; delay[20us] q[0]; h q[0]; c = measure q;").unwrap(), &s, Switches::default(), 40_000, 8).unwrap());
        assert!((free - 0.5).abs() < 0.01 && (echo - 0.5 * (1.0 - (-1f64).exp())).abs() < 0.01, "{free} {echo}");
    }
    #[test]
    fn heating_reaches_equilibrium_and_errors_add_up() {
        let mut n = noise(1, q(1e-6, 1e-6));
        n.qubits[0].p1 = 0.2;
        let o = ones(&run(&parse("qubit[1] q; bit[1] c; delay[20us] q[0]; c = measure q;").unwrap(), &n, Switches::default(), 40_000, 9).unwrap());
        assert!((o - 0.2).abs() < 0.01, "{o}");
        // depolarising: 100 flips with average error e leave a survival of 1/2 + 1/2 (1 - 2e)^100
        let mut n = noise(1, q(1e9, 1e9));
        n.qubits[0].gate1_error = 0.004;
        let p = Program { qubits: 1, bits: 1, ops: (0..100).map(|_| Op::R { q: 0, angle: PI, axis: 0.0 }).chain([Op::Measure { q: 0, c: 0 }]).collect() };
        let o = 1.0 - ones(&run(&p, &n, Switches::default(), 40_000, 10).unwrap());
        assert!((o - 0.5 * (1.0 + 0.992f64.powi(100))).abs() < 0.01, "{o}");
        assert!(1.0 - ones(&run(&p, &n, Switches { gates: false, ..Default::default() }, 1000, 10).unwrap()) == 1.0);
    }
    #[test]
    fn routing_keeps_the_result() {
        let near = vec![vec![1], vec![0, 2], vec![1, 3], vec![2]];
        let p = parse("qubit[4] q; bit[4] c; x q[0]; cx q[0],q[3]; cx q[3],q[1]; c = measure q;").unwrap();
        let (r, swaps) = route(&p, &near).unwrap();
        assert!(swaps >= 2);
        let mut n = noise(4, q(1e9, 1e9));
        n.pairs.retain(|k, _| k.1 - k.0 == 1);
        assert!(run(&p, &n, Switches::default(), 10, 1).is_err());
        assert_eq!(run(&r, &n, Switches::default(), 50, 1).unwrap().counts, vec![("1011".to_string(), 50)]);
    }
}
