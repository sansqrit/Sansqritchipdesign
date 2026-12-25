//! Runs programs and standard measurements on a design with the noise predicted for it, at any temperature.
use crate::analysis::{self, Analysis, Coupling, Qubit};
use crate::cpu;
use crate::devices::{self, Device, TunableCoupler};
use chip_core::{Design, Kind, Pdk};
use chip_layout::{Layout, Role};
use chip_physics::emulate::{self, Noise, Op, Outcome, PairNoise, Program, QubitNoise, Switches};
use chip_physics::line::Film;
use chip_physics::math::Rng;
use chip_physics::modal::{idle_error, Model};
use chip_physics::{line, E, PI};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Drive strength assumed for the cross-resonance gate between fixed-frequency transmons, Hz.
pub const CR_DRIVE: f64 = 40e6;
/// Error left after calibration on top of decoherence: published best values are a few 1e-4 to 1e-3.
pub const CALIBRATION: f64 = 1e-3;
/// Qubits of one component that take part in the emulator; a larger array offers these first.
const PER_DEVICE: usize = 64;

#[derive(Debug, Clone, Serialize)]
pub struct Site { pub name: String, pub component: String, pub kind: Kind, pub f_hz: f64, pub noise: QubitNoise }
/// Every qubit of the chip and the pairs that can interact.
pub struct Register { pub sites: Vec<Site>, pub pairs: BTreeMap<(usize, usize), PairNoise> }

fn transmon(q: &Qubit) -> QubitNoise {
    let r = q.readout.as_ref();
    QubitNoise { t1: q.t1_s, t2: q.t2_s.min(2.0 * q.t1_s), t2_star: q.t2_s.min(2.0 * q.t1_s), p1: q.excited_population, gate1_s: analysis::GATE_TIME, gate1_error: q.gate_error, readout_s: analysis::READOUT_TIME, readout_error: r.map_or(0.5, |r| r.error), reset_error: q.excited_population }
}
fn other(m: &Model) -> QubitNoise {
    let t2 = m.t2_s.min(2.0 * m.t1_s);
    // these qubits are prepared actively, by measurement, optical pumping or unloading
    QubitNoise { t1: m.t1_s, t2, t2_star: m.t2_star_s.min(t2), p1: m.excited, gate1_s: m.gate1_s, gate1_error: m.gate1_error, readout_s: m.readout_s, readout_error: m.readout_error, reset_error: m.readout_error.min(0.02) }
}
/// Length and error of the two-qubit gate that suits a pair of transmons.
pub fn transmon_gate(a: &Qubit, b: &Qubit, c: &Coupling) -> PairNoise {
    let j = c.j_hz.abs().max(1.0);
    let seconds = if a.tunable || b.tunable {
        // tune |11> onto |02> for one full period
        1.0 / (2.0 * 2f64.sqrt() * j) + 5e-9
    } else {
        let (d, al) = (c.detuning_hz, a.alpha_hz);
        let zx = (j * CR_DRIVE / d.abs().max(1e6) * (al / (al + d)).abs()).min(10e6);
        1.0 / (4.0 * zx) + 40e-9
    }.clamp(20e-9, 2e-6);
    // the unwanted ZZ interaction during the gate, after the single-qubit part is corrected
    let phase = 2.0 * PI * c.zz_hz * seconds;
    let zz = if a.tunable || b.tunable { 0.0 } else { 0.8 * (phase / 4.0).sin().powi(2) };
    PairNoise { seconds, error: (idle_error(seconds, a.t1_s.min(b.t1_s), a.t2_s.min(b.t2_s), 2) + zz + CALIBRATION).min(0.75) }
}
pub fn register(l: &Layout, qubits: &[Qubit], couplings: &[Coupling], couplers: &[TunableCoupler], others: &[Device]) -> Register {
    let mut sites: Vec<Site> = qubits.iter().map(|q| Site { name: q.id.clone(), component: q.id.clone(), kind: if q.tunable { Kind::Xmon } else { Kind::Pocket }, f_hz: q.f01_hz, noise: transmon(q) }).collect();
    let mut pairs = BTreeMap::new();
    let at = |id: &str| qubits.iter().position(|q| q.id == id);
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    for c in couplings { if let (Some(a), Some(b)) = (at(&c.a), at(&c.b)) { pairs.insert(key(a, b), transmon_gate(&qubits[a], &qubits[b], c)); } }
    for k in couplers {
        if let (Some(a), Some(b)) = (at(&k.qubits[0]), at(&k.qubits[1])) {
            let seconds = (1.0 / (2.0 * 2f64.sqrt() * k.on_hz.abs().max(1e5)) + 5e-9).clamp(20e-9, 2e-6);
            let (p, q) = (&qubits[a], &qubits[b]);
            pairs.insert(key(a, b), PairNoise { seconds, error: idle_error(seconds, p.t1_s.min(q.t1_s), p.t2_s.min(q.t2_s), 2) + CALIBRATION });
        }
    }
    let mut span: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for x in others {
        let Some(m) = &x.model else { continue };
        let first = sites.len();
        for name in x.qubits.iter().take(PER_DEVICE) { sites.push(Site { name: name.clone(), component: x.id.clone(), kind: x.kind, f_hz: m.f_hz, noise: other(m) }); }
        let end = sites.len();
        span.insert(&x.id, (first, end));
        let g = PairNoise { seconds: m.gate2_s, error: m.gate2_error };
        for a in first..end { for b in a + 1..end { if x.all_to_all || b == a + 1 { pairs.insert((a, b), g); } } }
    }
    let model = |id: &str| others.iter().find(|x| x.id == id).and_then(|x| x.model.as_ref());
    for w in &l.wires {
        let (a, b) = (&w.a, &w.b);
        match w.role {
            Role::Coupler => {
                // the pin on the right of a row belongs to its last qubit
                let end = |c: &chip_core::PinRef| at(&c.c).or_else(|| span.get(c.c.as_str()).filter(|s| s.1 > s.0).map(|s| if c.p == "e" { s.1 - 1 } else { s.0 }));
                if let (Some(i), Some(j)) = (end(a), end(b)) {
                    if i == j || pairs.contains_key(&key(i, j)) { continue; }
                    let (p, q) = (&sites[i].noise, &sites[j].noise);
                    let seconds = model(&a.c).or(model(&b.c)).map_or(200e-9, |m| m.gate2_s).max(200e-9);
                    // links between different kinds are young technology: published errors are a few percent
                    pairs.insert(key(i, j), PairNoise { seconds, error: (0.02 + idle_error(seconds, p.t1.min(q.t1), p.t2.min(q.t2), 2)).min(0.75) });
                }
            }
            Role::Transport => {
                if let (Some(p), Some(q), Some(m)) = (span.get(a.c.as_str()), span.get(b.c.as_str()), model(&a.c)) {
                    for i in p.0..p.1 { for j in q.0..q.1 { pairs.insert(key(i, j), PairNoise { seconds: m.gate2_s + 1e-3, error: (m.gate2_error + 1e-3).min(0.75) }); } }
                }
            }
            _ => {}
        }
    }
    Register { sites, pairs }
}
impl Register {
    pub fn of(a: &Analysis, l: &Layout) -> Register { register(l, &a.qubits, &a.couplings, &a.couplers, &a.devices) }
    /// Connected group of `n` qubits with low error, or the ones the user names.
    pub fn choose(&self, n: usize, names: &[String]) -> Result<Vec<usize>, String> {
        if !names.is_empty() {
            let v: Vec<usize> = names.iter().map(|x| self.sites.iter().position(|s| s.name == *x).ok_or(format!("there is no qubit '{x}'"))).collect::<Result<_, _>>()?;
            if v.len() < n { return Err(format!("the program uses {n} qubits, but {} are chosen", v.len())); }
            if (1..v.len()).any(|i| v[..i].contains(&v[i])) { return Err("a qubit is chosen twice".into()); }
            return Ok(v);
        }
        if self.sites.len() < n { return Err(format!("the program uses {n} qubits, but this chip has {}", self.sites.len())); }
        let mut near: Vec<Vec<(usize, f64)>> = vec![vec![]; self.sites.len()];
        for (&(a, b), p) in &self.pairs { near[a].push((b, p.error)); near[b].push((a, p.error)); }
        let cost = |i: usize| self.sites[i].noise.gate1_error + self.sites[i].noise.readout_error;
        let step = (self.sites.len() / 200).max(1);
        let mut best: Option<(f64, Vec<usize>)> = None;
        for s in (0..self.sites.len()).step_by(step) {
            let (mut v, mut c) = (vec![s], cost(s));
            while v.len() < n {
                let next = v.iter().flat_map(|i| near[*i].iter()).filter(|x| !v.contains(&x.0)).map(|x| (x.1 + cost(x.0), x.0)).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((e, i)) = next else { break };
                v.push(i);
                c += e;
            }
            if v.len() == n && best.as_ref().is_none_or(|b| c < b.0) { best = Some((c, v)); }
        }
        best.map(|b| b.1).ok_or_else(|| format!("no {n} qubits of this chip are connected to each other"))
    }
    pub fn noise(&self, v: &[usize]) -> Noise {
        let mut pairs = BTreeMap::new();
        for i in 0..v.len() { for j in i + 1..v.len() { if let Some(p) = self.pairs.get(&(v[i].min(v[j]), v[i].max(v[j]))) { pairs.insert((i, j), *p); } } }
        Noise { qubits: v.iter().map(|i| self.sites[*i].noise).collect(), pairs }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Job {
    pub text: String,
    #[serde(default = "thousand")]
    pub shots: usize,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub on: Switches,
    /// Names of the qubits to use; empty lets the program choose.
    #[serde(default)]
    pub qubits: Vec<String>,
    /// Also return the state after every step.
    #[serde(default)]
    pub frames: bool,
}
fn thousand() -> usize { 1000 }
#[derive(Debug, Clone, Serialize)]
pub struct Ran { pub qubits: Vec<Site>, pub swaps: usize, pub two_qubit_gates: Vec<(usize, usize, PairNoise)>, pub outcome: Outcome, pub frames: Vec<emulate::Frame> }

pub fn run(r: &Register, job: &Job) -> Result<Ran, String> {
    let p = emulate::parse(&job.text)?;
    if !(1..=100_000).contains(&job.shots) { return Err("shots must be 1 to 100000".into()); }
    if job.qubits.len() > emulate::MAX_QUBITS { return Err(format!("choose at most {} qubits", emulate::MAX_QUBITS)); }
    let v = r.choose(p.qubits, &job.qubits)?;
    let n = r.noise(&v);
    let (p, swaps) = fit(&p, &n)?;
    // cost grows with states x gates x shots; keep a run within some seconds
    if (1usize << p.qubits) as f64 * p.ops.len() as f64 * job.shots as f64 > 4e10 { return Err("this run would take too long; use fewer shots, qubits or gates".into()); }
    let outcome = emulate::run(&p, &n, job.on, job.shots, job.seed)?;
    // 400 runs per frame hold the scatter of a Bloch vector near 5 %
    let small = (1usize << p.qubits) as f64 * (p.ops.len() as f64).powi(2) * 200.0 < 2e9;
    let frames = if job.frames && small { emulate::frames(&p, &n, job.on, 400, job.seed)? } else { vec![] };
    Ok(Ran { frames, qubits: v.iter().map(|i| r.sites[*i].clone()).collect(), swaps, two_qubit_gates: n.pairs.iter().map(|(k, x)| (k.0, k.1, *x)).collect(), outcome })
}
fn fit(p: &Program, n: &Noise) -> Result<(Program, usize), String> {
    let near: Vec<Vec<usize>> = (0..n.qubits.len()).map(|i| n.pairs.keys().filter_map(|k| if k.0 == i { Some(k.1) } else if k.1 == i { Some(k.0) } else { None }).collect()).collect();
    emulate::route(p, &near)
}
pub fn control(r: &Register, d: &Design, text: &str, shots: usize, seed: u64, clock_hz: Option<f64>) -> Result<cpu::Finish, String> {
    let code = cpu::assemble(text)?;
    let n = code.qubits();
    let v = r.choose(n, &[])?;
    let clock = clock_hz.or_else(|| d.components.iter().find(|c| c.kind == Kind::ControlCpu).map(|c| chip_layout::cells::param(c, "clock_mhz") * 1e6)).unwrap_or(200e6);
    if !(1e5..=1e10).contains(&clock) || !(1..=5000).contains(&shots) { return Err("the clock must be 0.1 MHz to 10 GHz and the runs 1 to 5000".into()); }
    cpu::run(&code, &r.noise(&v), clock, shots, seed)
}

// ── standard measurements ───────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Found { pub label: String, pub measured: f64, pub predicted: f64, pub unit: &'static str }
#[derive(Debug, Clone, Serialize)]
pub struct Curve { pub kind: String, pub x_label: &'static str, pub x_unit: &'static str, pub y_label: &'static str, pub x: Vec<f64>, pub y: Vec<f64>, pub fit: Vec<f64>, pub found: Vec<Found>, pub qubits: Vec<String> }

/// Best time constant for y = a + b g(x, tau), scanning tau and solving a and b exactly.
fn fit_tau(x: &[f64], y: &[f64], lo: f64, hi: f64, g: impl Fn(f64, f64) -> f64) -> (f64, Vec<f64>) {
    let solve = |tau: f64| {
        let m: Vec<f64> = x.iter().map(|x| g(*x, tau)).collect();
        let n = x.len() as f64;
        let (sm, sy) = (m.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
        let b = m.iter().zip(y).map(|(m, y)| (m - sm) * (y - sy)).sum::<f64>() / m.iter().map(|m| (m - sm).powi(2)).sum::<f64>().max(1e-30);
        let f: Vec<f64> = m.iter().map(|m| sy + b * (m - sm)).collect();
        (f.iter().zip(y).map(|(f, y)| (f - y).powi(2)).sum::<f64>(), f)
    };
    let (mut a, mut b) = (lo.ln(), hi.ln());
    for _ in 0..6 {
        let s = (b - a) / 40.0;
        let k = (0..=40).map(|i| a + s * i as f64).min_by(|p, q| solve(p.exp()).0.total_cmp(&solve(q.exp()).0)).unwrap();
        (a, b) = (k - 1.5 * s, k + 1.5 * s);
    }
    let t = (0.5 * (a + b)).exp();
    (t, solve(t).1)
}
pub fn experiment(r: &Register, kind: &str, qubit: &str, shots: usize, seed: u64) -> Result<Curve, String> {
    if !(10..=20_000).contains(&shots) { return Err("shots must be 10 to 20000".into()); }
    let on = Switches::default();
    let names: Vec<String> = if qubit.is_empty() { vec![] } else { vec![qubit.into()] };
    let v = r.choose(1, &names)?;
    let n = r.noise(&v[..1]);
    let q = n.qubits[0];
    let ones = |ops: Vec<Op>, k: usize| -> Result<f64, String> {
        let p = Program { qubits: 1, bits: 1, ops: ops.into_iter().chain([Op::Measure { q: 0, c: 0 }]).collect() };
        let o = emulate::run(&p, &n, on, shots, seed.wrapping_add(7919 * k as u64))?;
        Ok(o.counts.iter().filter(|c| c.0 == "1").map(|c| c.1).sum::<usize>() as f64 / shots as f64)
    };
    let rx = |angle: f64| Op::R { q: 0, angle, axis: 0.0 };
    let wait = |seconds: f64| Op::Delay { q: 0, seconds };
    let grid = |end: f64| -> Vec<f64> { (0..=30).map(|i| end * i as f64 / 30.0).collect() };
    let run = |x: &[f64], f: &dyn Fn(f64) -> Vec<Op>| -> Result<Vec<f64>, String> { x.iter().enumerate().map(|(k, t)| ones(f(*t), k)).collect() };
    let name = vec![r.sites[v[0]].name.clone()];
    let curve = |x_label, x_unit, y_label, x, y, fit, found| Curve { kind: kind.into(), x_label, x_unit, y_label, x, y, fit, found, qubits: name.clone() };
    let found = |label: &str, measured, predicted, unit| Found { label: label.into(), measured, predicted, unit };
    Ok(match kind {
        "rabi" => {
            let x = grid(4.0 * PI);
            let y = run(&x, &|a| vec![rx(a)])?;
            let (_, f) = fit_tau(&x, &y, 0.999, 1.001, |x, _| x.cos());
            let vis = f.iter().cloned().fold(0.0, f64::max) - f.iter().cloned().fold(1.0, f64::min);
            // preparation and readout errors shrink the contrast
            let want = (1.0 - 2.0 * q.reset_error) * (1.0 - 2.0 * q.readout_error);
            curve("Pulse angle", "rad", "Probability of 1", x, y, f, vec![found("Contrast", vis, want, "")])
        }
        "t1" => {
            let x = grid(4.0 * q.t1);
            let y = run(&x, &|t| vec![rx(PI), wait(t)])?;
            let (t, f) = fit_tau(&x, &y, q.t1 / 30.0, q.t1 * 30.0, |x, t| (-x / t).exp());
            curve("Waiting time", "s", "Probability of 1", x, y, f, vec![found("T1", t, q.t1, "s")])
        }
        "echo" => {
            let x = grid(4.0 * q.t2);
            let y = run(&x, &|t| vec![rx(PI / 2.0), wait(t / 2.0), rx(PI), wait(t / 2.0), rx(PI / 2.0)])?;
            let (t, f) = fit_tau(&x, &y, q.t2 / 30.0, q.t2 * 30.0, |x, t| (-x / t).exp());
            curve("Waiting time", "s", "Probability of 1", x, y, f, vec![found("T2 echo", t, q.t2, "s")])
        }
        "ramsey" => {
            // the second pulse turns its axis with time, which draws three fringes over the scan
            let end = 3.0 * q.t2_star;
            let w = 6.0 * PI / end;
            let x = grid(end);
            let y = run(&x, &|t| vec![rx(PI / 2.0), wait(t), Op::Rz { q: 0, angle: w * t }, rx(PI / 2.0)])?;
            let (t, f) = fit_tau(&x, &y, q.t2_star / 30.0, q.t2_star * 30.0, |x, t| {
                let slow = (1.0 / t - 1.0 / q.t2).max(0.0);
                (w * x).cos() * (-x / t.max(q.t2)).exp().min((-x / q.t2).exp()) * (-(slow * x).powi(2)).exp()
            });
            curve("Waiting time", "s", "Probability of 1", x, y, f, vec![found("T2 star", t.min(q.t2), q.t2_star, "s")])
        }
        "rb" => {
            // random quarter turns followed by their inverse, so that a perfect qubit always returns to 0
            let top = (1.2 / q.gate1_error.max(1e-4)).clamp(20.0, 4000.0);
            let x: Vec<f64> = (0..=14).map(|i| (2.0 * (top / 2.0 * (i as f64 / 14.0).powi(2)).round()).max(2.0 * i as f64)).collect();
            let mut rng = Rng(seed ^ 0xA5A5);
            let mut y = vec![];
            for (k, m) in x.iter().enumerate() {
                // several random sequences per length
                let mut s = 0.0;
                for j in 0..5 {
                    let seq: Vec<Op> = (0..*m as usize / 2).map(|_| Op::R { q: 0, angle: PI / 2.0, axis: PI / 2.0 * (rng.uniform() * 4.0).floor() }).collect();
                    let back = seq.iter().rev().map(|o| if let Op::R { q, angle, axis } = *o { Op::R { q, angle: -angle, axis } } else { *o });
                    let ops: Vec<Op> = seq.iter().copied().chain(back).collect();
                    s += 1.0 - ones(ops, 100 * k + j)?;
                }
                y.push(s / 5.0);
            }
            // y = 1/2 + b exp(-m / M) with the level at 1/2 known
            let z: Vec<f64> = y.iter().map(|v| v - 0.5).collect();
            let (mut best, mut at) = (f64::MAX, (1.0, 0.0));
            for i in 0..=600 {
                let m = top / 50.0 * 2500f64.powf(i as f64 / 600.0);
                let g: Vec<f64> = x.iter().map(|x| (-x / m).exp()).collect();
                let b = g.iter().zip(&z).map(|(a, b)| a * b).sum::<f64>() / g.iter().map(|a| a * a).sum::<f64>();
                let e: f64 = g.iter().zip(&z).map(|(a, y)| (b * a - y).powi(2)).sum();
                if e < best { best = e; at = (m, b); }
            }
            let fit = x.iter().map(|x| 0.5 + at.1 * (-x / at.0).exp()).collect();
            curve("Number of pulses", "", "Probability of return", x, y, fit, vec![found("Error per pulse", 0.5 * (1.0 - (-1.0 / at.0).exp()), q.gate1_error, "")])
        }
        "readout" => {
            let y = vec![ones(vec![], 0)?, ones(vec![rx(PI)], 1)?];
            // preparation and the pulse add to the readout error
            curve("Prepared state", "", "Read as 1", vec![0.0, 1.0], y.clone(), vec![], vec![found("Average assignment error", 0.5 * (y[0] + 1.0 - y[1]), q.readout_error + q.reset_error + 0.5 * q.gate1_error, "")])
        }
        "ghz" => {
            let most = r.sites.len().min(8);
            if most < 2 { return Err("this needs two connected qubits".into()); }
            let (mut x, mut y, mut p, mut used) = (vec![], vec![], vec![], vec![]);
            for n in 2..=most {
                let Ok(v) = r.choose(n, &[]) else { break };
                let noise = r.noise(&v);
                // every new qubit joins through a neighbour that is already in the state
                let mut ops = vec![Op::H { q: 0 }];
                for b in 1..n { let a = (0..b).find(|a| noise.pairs.contains_key(&(*a, b))).ok_or("not connected")?; ops.push(Op::Cx { a, b }); }
                ops.push(Op::Barrier);
                ops.extend((0..n).map(|q| Op::Measure { q, c: q }));
                let o = emulate::run(&Program { qubits: n, bits: n, ops }, &noise, on, shots, seed + n as u64)?;
                x.push(n as f64);
                y.push(o.counts.iter().filter(|c| !c.0.contains('0') || !c.0.contains('1')).map(|c| c.1).sum::<usize>() as f64 / shots as f64);
                p.push(o.budget.iter().map(|b| 1.0 - b.1.min(1.0)).product::<f64>());
                used = v;
            }
            if x.is_empty() { return Err("no two qubits of this chip are connected".into()); }
            let k = x.len() - 1;
            let mut c = curve("Entangled qubits", "", "Share of 00...0 and 11...1", x.clone(), y.clone(), p.clone(), vec![found(&format!("Success with {} qubits", x[k]), y[k], p[k], "")]);
            c.qubits = used.iter().map(|i| r.sites[*i].name.clone()).collect();
            c
        }
        _ => return Err(format!("unknown measurement '{kind}'")),
    })
}

// ── temperature ─────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Warm { pub temperature_k: f64, pub t1_s: f64, pub t2_s: f64, pub excited: f64, pub readout_error: f64, pub bell: Option<f64>, pub works: bool }
/// The same chip at other temperatures: one good qubit, and a Bell pair where two qubits are connected.
/// The finished chip at another temperature. The layout, and with it every junction, stays as it was made.
pub fn at(d: &Design, pdk: &Pdk, l: &Layout, a: &Analysis, t: f64) -> Register {
    let mut d = d.clone();
    d.operating.stage_temperature_k = t;
    let (q, c) = analysis::transmons(&d, pdk, l, None);
    register(l, &q, &c, &a.couplers, &devices::all(&d, pdk, l, t))
}
pub fn temperature_sweep(d: &Design, pdk: &Pdk, l: &Layout, a: &Analysis, shots: usize) -> Result<Vec<Warm>, String> {
    let r = Register::of(a, l);
    let v = r.choose(2, &[]).or_else(|_| r.choose(1, &[]))?;
    let keep: Vec<String> = v.iter().map(|i| r.sites[*i].component.clone()).collect();
    // the same qubits at every temperature
    let names: Vec<String> = v.iter().map(|i| r.sites[*i].name.clone()).collect();
    let cold = keep.iter().any(|k| d.component(k).is_some_and(|c| c.kind.modality() == "superconducting"));
    let (lo, hi) = if cold { (0.01, 0.9) } else if d.operating.stage_temperature_k <= 1.5 { (0.02, 4.0) } else { (4.0, 350.0) };
    let mut small = d.clone();
    // the pair and what lies between them
    small.system = None;
    (0..=14).map(|i| {
        let t: f64 = lo * f64::powf(hi / lo, i as f64 / 14.0);
        small.operating.stage_temperature_k = t;
        let (q, c) = analysis::transmons(&small, pdk, l, Some(&keep));
        let others: Vec<Device> = small.components.iter().filter(|c| keep.contains(&c.id)).filter_map(|c| devices::device(c, &small, pdk, l, t)).collect();
        let reg = register(l, &q, &c, &a.couplers, &others);
        let v = reg.choose(names.len(), &names)?;
        let n = reg.noise(&v);
        let bell = if v.len() == 2 {
            let p = Program { qubits: 2, bits: 2, ops: vec![Op::H { q: 0 }, Op::Cx { a: 0, b: 1 }, Op::Barrier, Op::Measure { q: 0, c: 0 }, Op::Measure { q: 1, c: 1 }] };
            emulate::run(&p, &n, Switches::default(), shots, 11 + i as u64)?.fidelity
        } else { None };
        let x = n.qubits[0];
        Ok(Warm { temperature_k: t, t1_s: x.t1, t2_s: x.t2, excited: x.p1, readout_error: x.readout_error, bell, works: !cold || t < 0.9 * pdk.stack.jj_tc_k })
    }).collect()
}

// ── superconductors ─────────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Material { pub id: &'static str, pub name: &'static str, pub tc_k: f64, pub lambda_nm: f64, pub field_t: f64, pub used_for: &'static str }
/// Typical thin-film values. Films vary by tens of percent with deposition; measure your own.
pub const MATERIALS: &[Material] = &[
    Material { id: "al", name: "Aluminium", tc_k: 1.2, lambda_nm: 50.0, field_t: 0.01, used_for: "Josephson junctions and most qubits" },
    Material { id: "ta", name: "Tantalum (alpha)", tc_k: 4.3, lambda_nm: 150.0, field_t: 0.08, used_for: "Qubits with long lifetimes" },
    Material { id: "nb", name: "Niobium", tc_k: 9.2, lambda_nm: 85.0, field_t: 0.18, used_for: "Resonators and wiring" },
    Material { id: "tin", name: "Titanium nitride", tc_k: 4.5, lambda_nm: 500.0, field_t: 1.0, used_for: "Low-loss resonators, inductors" },
    Material { id: "nbtin", name: "Niobium titanium nitride", tc_k: 13.0, lambda_nm: 275.0, field_t: 9.0, used_for: "Circuits in magnetic fields, photon detectors" },
    Material { id: "nbn", name: "Niobium nitride", tc_k: 15.0, lambda_nm: 250.0, field_t: 9.0, used_for: "Photon detectors" },
];
#[derive(Debug, Clone, Serialize)]
pub struct Superconductor { pub temperature_k: Vec<f64>, pub gap_ev: Vec<f64>, pub lambda_m: Vec<f64>, pub quality: Vec<f64>, pub broken_pairs: Vec<f64>, pub frequency_shift: Vec<f64>, pub field_t: Vec<f64> }
pub fn superconductor(tc: f64, lambda_nm: f64, thickness_nm: f64, field_t: f64, er: f64, f: f64) -> Superconductor {
    let film = Film { thickness_m: thickness_nm * 1e-9, tc, lambda0_m: lambda_nm * 1e-9 };
    let base = line::cpw(10e-6, 6e-6, er, film, 0.02 * tc);
    let t: Vec<f64> = (1..=60).map(|i| tc * 0.98 * i as f64 / 60.0).collect();
    let each = |g: &dyn Fn(f64) -> f64| t.iter().map(|t| g(*t)).collect::<Vec<f64>>();
    Superconductor {
        gap_ev: each(&|t| film.gap(t) / E), lambda_m: each(&|t| film.lambda(t)),
        quality: each(&|t| line::conductor_q(&line::cpw(10e-6, 6e-6, er, film, t), film, f, t).min(1e12)),
        broken_pairs: each(&|t| devices::thermal_qp(tc, t)), frequency_shift: each(&|t| line::cpw(10e-6, 6e-6, er, film, t).v / base.v - 1.0),
        field_t: each(&|t| field_t * (1.0 - (t / tc).powi(2))), temperature_k: t,
    }
}

// ── light ───────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Optics {
    pub source: String,
    /// Probability that a pulse ends in a click, step by step.
    pub path: Vec<(String, f64)>,
    pub efficiency: f64,
    pub clicks_per_s: f64,
    /// Coincidences behind a beam splitter against the delay between two photons.
    pub delay_s: Vec<f64>,
    pub coincidence: Vec<f64>,
    pub visibility: f64,
    /// Rate at which n photons all arrive, n = 1 to 8.
    pub multiphoton: Vec<f64>,
}
/// Follows the light from the first source over the waveguides to a detector or fibre.
pub fn optics(d: &Design, l: &Layout, dev: &[Device]) -> Option<Optics> {
    let get = |id: &str| dev.iter().find(|x| x.id == id);
    let src = dev.iter().find(|x| matches!(x.kind, Kind::PhotonSource | Kind::PairSource))?;
    let part = src.part.as_ref()?;
    let value = |label: &str| part.values.iter().find(|v| v.label.starts_with(label)).map_or(0.0, |v| v.value);
    let mut path = vec![(format!("{} makes a photon", src.id), part.efficiency)];
    let (mut at, mut seen) = (src.id.clone(), vec![src.id.clone()]);
    while let Some(w) = l.wires.iter().find(|w| w.role == Role::Optical && ((w.a.c == at && !seen.contains(&w.b.c)) || (w.b.c == at && !seen.contains(&w.a.c)))) {
        let next = if w.a.c == at { w.b.c.clone() } else { w.a.c.clone() };
        // silicon nitride guide, 10 dB/m
        path.push((format!("guide {}", w.id), 10f64.powf(-10.0 * w.length * 1e-6 / 10.0)));
        if let Some(p) = get(&next).and_then(|x| x.part.as_ref()) { path.push((next.clone(), p.efficiency)); }
        seen.push(next.clone());
        at = next;
        if d.component(&at).is_some_and(|c| matches!(c.kind, Kind::Snspd | Kind::Grating)) { break; }
    }
    let efficiency: f64 = path.iter().map(|p| p.1).product();
    let led = src.kind == Kind::PhotonSource;
    let (rate, tau, g2, overlap) = if led {
        (chip_layout::cells::param(d.component(&src.id)?, "rate_mhz") * 1e6, value("Emission time"), value("g2(0)"), value("Photon overlap"))
    } else { (value("Pair rate") / part.efficiency, 1.0 / (2.0 * PI * value("Line width")), value("Heralded g2(0)").min(1.0), 0.95) };
    let visibility = (overlap * (1.0 - g2) / (1.0 + g2)).max(0.0);
    let delay_s: Vec<f64> = (-40..=40).map(|i| i as f64 * tau / 8.0).collect();
    Some(Optics { source: src.id.clone(), efficiency, clicks_per_s: rate * efficiency, coincidence: delay_s.iter().map(|t| 0.5 * (1.0 - visibility * (-t.abs() / tau).exp())).collect(), delay_s, visibility, multiphoton: (1..=8).map(|n| rate * efficiency.powi(n)).collect(), path })
}

/// Programs offered in the interface and used in the tutorials: id, name, explanation, text.
pub const PROGRAMS: &[(&str, &str, &str, &str)] = &[
    ("bell", "Bell pair", "Two qubits that always agree. The simplest proof of entanglement.", "qubit[2] q;\nbit[2] c;\nh q[0];\ncx q[0], q[1];\nc = measure q;\n"),
    ("ghz", "Five-qubit GHZ state", "All 0 or all 1. Every error shows up as a mixed result.", "qubit[5] q;\nbit[5] c;\nh q[0];\ncx q[0], q[1];\ncx q[1], q[2];\ncx q[2], q[3];\ncx q[3], q[4];\nc = measure q;\n"),
    ("bv", "Hidden number (Bernstein-Vazirani)", "Finds the hidden number 101 with one question instead of three.", "qubit[4] q;\nbit[3] c;\nx q[3];\nh q;\n// the hidden number is 101\ncx q[0], q[3];\ncx q[2], q[3];\nh q[0];\nh q[1];\nh q[2];\nmeasure q[0] -> c[0];\nmeasure q[1] -> c[1];\nmeasure q[2] -> c[2];\n"),
    ("grover", "Grover search", "Finds the marked item 11 among four in a single step.", "qubit[2] q;\nbit[2] c;\nh q;\n// mark 11\ncz q[0], q[1];\n// amplify\nh q;\nx q;\ncz q[0], q[1];\nx q;\nh q;\nc = measure q;\n"),
    ("teleport", "Teleportation", "Moves an unknown state to another qubit with one Bell pair and two classical bits. The result 0 in the last bit means success.", "qubit[3] q;\nbit[3] c;\n// the state to send\nry(1.0) q[0];\n// Bell pair\nh q[1];\ncx q[1], q[2];\n// measure sender\ncx q[0], q[1];\nh q[0];\nmeasure q[0] -> c[0];\nmeasure q[1] -> c[1];\n// correct receiver\nif (c[1]==1) x q[2];\nif (c[0]==1) z q[2];\n// undo the state: should give 0\nry(-1.0) q[2];\nmeasure q[2] -> c[2];\n"),
    ("repetition", "Error correction (repetition code)", "Three data qubits and two checks find a flipped bit. An error is put on the middle qubit; both checks answer 1.", "qubit[5] q;\nbit[5] c;\n// data: q0 q2 q4, checks: q1 q3\nx q[2];\ncx q[0], q[1];\ncx q[2], q[1];\ncx q[2], q[3];\ncx q[4], q[3];\nmeasure q[1] -> c[1];\nmeasure q[3] -> c[3];\n// both checks answer 1, which points at q2\nmeasure q[0] -> c[0];\nmeasure q[2] -> c[2];\nmeasure q[4] -> c[4];\n"),
    ("qft", "Fourier transform", "Turns a repeating pattern into its frequency. Here the input 5 returns after the transform and its inverse.", "qubit[3] q;\nbit[3] c;\nx q[0];\nx q[2];\nh q[2];\ncp(pi/2) q[1], q[2];\ncp(pi/4) q[0], q[2];\nh q[1];\ncp(pi/2) q[0], q[1];\nh q[0];\n// and back\nh q[0];\ncp(-pi/2) q[0], q[1];\nh q[1];\ncp(-pi/4) q[0], q[2];\ncp(-pi/2) q[1], q[2];\nh q[2];\nc = measure q;\n"),
    ("ising", "Magnet simulation (Ising)", "Four spins that push on their neighbours in a sideways field, in five time steps.", "qubit[4] q;\nbit[4] c;\nrzz(0.4) q[0], q[1]; rzz(0.4) q[1], q[2]; rzz(0.4) q[2], q[3];\nrx(0.6) q;\nrzz(0.4) q[0], q[1]; rzz(0.4) q[1], q[2]; rzz(0.4) q[2], q[3];\nrx(0.6) q;\nrzz(0.4) q[0], q[1]; rzz(0.4) q[1], q[2]; rzz(0.4) q[2], q[3];\nrx(0.6) q;\nrzz(0.4) q[0], q[1]; rzz(0.4) q[1], q[2]; rzz(0.4) q[2], q[3];\nrx(0.6) q;\nrzz(0.4) q[0], q[1]; rzz(0.4) q[1], q[2]; rzz(0.4) q[2], q[3];\nrx(0.6) q;\nc = measure q;\n"),
];
/// Controller programs: id, name, explanation, text.
pub const CONTROLLER: &[(&str, &str, &str, &str)] = &[
    ("reset", "Active reset", "Reads the qubit and flips it until it answers 0. The reaction time decides how well this works.", "# a0 returns the number of tries\n      li   a0, 0\n      q.h  q0            # start in a random state\ntry:  q.meas t0, q0\n      beqz t0, done\n      q.x  q0\n      addi a0, a0, 1\n      li   t1, 10\n      blt  a0, t1, try\ndone: ecall\n"),
    ("bell", "Bell pair, compare results", "a0 is 0 when both qubits agree and 1 when they differ.", "      q.h  q0\n      q.cx q0, q1\n      q.meas t0, q0\n      q.meas t1, q1\n      xor  a0, t0, t1\n      ecall\n"),
    ("wait", "Lifetime from a loop", "Flips the qubit, waits, and counts how often it is still 1 in 20 tries.", "      li   a0, 0\n      li   s0, 20\nnext: q.reset q0\n      q.x  q0\n      q.wait 2000        # cycles\n      q.meas t0, q0\n      add  a0, a0, t0\n      addi s0, s0, -1\n      bnez s0, next\n      ecall\n"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::{lattice, Lattice};
    fn grid() -> (Design, Pdk, Layout, Register) {
        let (d, p) = (lattice("g", "g", Lattice::Grid, 6, true).unwrap(), Pdk::demo());
        let l = chip_layout::elaborate(&d, &p).unwrap();
        let r = Register::of(&crate::analyze(&d, &p, &l), &l);
        (d, p, l, r)
    }
    #[test]
    fn programs_and_measurements_on_a_real_layout() {
        let (d, p, l, r) = grid();
        for (id, _, _, text) in PROGRAMS {
            let o = run(&r, &Job { text: text.to_string(), shots: 400, seed: 1, on: Default::default(), qubits: vec![], frames: false }).unwrap_or_else(|e| panic!("{id}: {e}"));
            let quiet = Switches { relaxation: false, dephasing: false, gates: false, readout: false, preparation: false };
            let best = run(&r, &Job { text: text.to_string(), shots: 400, seed: 1, on: quiet, qubits: vec![], frames: false }).unwrap().outcome;
            let top = |s: &str| best.counts[0].0 == s && best.counts[0].1 == 400;
            match *id { "bv" => assert!(top("101")), "grover" => assert!(top("11")), "qft" => assert!(top("101")), "repetition" => assert!(top("01110"), "{:?}", best.counts), "teleport" => assert!(best.counts.iter().all(|c| c.0.starts_with('0'))), _ => {} }
            if let Some(f) = o.outcome.fidelity { assert!(f > 0.5 && f < 1.0, "{id}: {f} {:?} {:?}", o.outcome.budget, o.two_qubit_gates); }
        }
        for k in ["rabi", "t1", "echo", "ramsey", "rb", "readout", "ghz"] {
            let c = experiment(&r, k, "", 2000, 3).unwrap();
            let f = &c.found[0];
            let limit = if k == "rb" || k == "readout" { 0.4 } else { 0.15 };
            assert!((f.measured / f.predicted - 1.0).abs() < limit, "{k}: measured {} predicted {}", f.measured, f.predicted);
        }
        for (id, _, _, text) in CONTROLLER { assert!(control(&r, &d, text, 100, 1, None).unwrap().shots == 100, "{id}"); }
        let w = temperature_sweep(&d, &p, &l, &crate::analyze(&d, &p, &l), 1500).unwrap();
        assert!(w.windows(2).all(|x| x[1].excited > x[0].excited * 0.97) && w[14].excited > 0.35, "a warm qubit ends in balance with its surroundings: {w:?}");
        assert!(w[0].bell.unwrap() > w[10].bell.unwrap() + 0.1 && w[0].t1_s > w[12].t1_s, "{w:?}");
        assert!(run(&r, &Job { text: PROGRAMS[0].3.into(), shots: 10, seed: 1, on: Default::default(), qubits: vec!["Q1".into(), "Q99".into()], frames: false }).is_err());
    }
    #[test]
    fn superconductors_fail_when_warm() {
        let s = superconductor(9.2, 85.0, 150.0, 0.18, 11.45, 6e9);
        assert!((s.gap_ev[0] * 1e3 - 1.4).abs() < 0.1, "niobium gap 1.4 meV");
        assert!(s.quality.windows(2).all(|w| w[1] <= w[0]) && s.frequency_shift[58] < -0.01 && s.gap_ev[59] < 0.4 * s.gap_ev[0], "{:?} {:?}", s.quality, s.frequency_shift);
    }
}
