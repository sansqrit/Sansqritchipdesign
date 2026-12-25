//! Control processor model: a 32-bit RISC-V core (RV32I without byte access, plus multiply) with a few extra
//! instructions that play pulses and read qubits. It shows whether a controller is fast enough to react.
//! Extra instructions: q.x q.y q.z q.h q.sx q.reset qN; q.cx q.cz qA, qB; q.meas rd, qN; q.wait cycles; q.time rd.
use chip_physics::emulate::{Live, Noise, Op};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
enum I {
    /// rd, rs1, rs2 or immediate, operation
    Alu(usize, usize, Arg, Alu),
    Lui(usize, i32),
    Load(usize, usize, i32),
    Store(usize, usize, i32),
    Branch(usize, usize, Cmp, usize),
    Jal(usize, usize),
    Jalr(usize, usize, i32),
    Q(Op),
    Meas(usize, usize),
    Wait(Arg),
    Time(usize),
    Stop,
}
#[derive(Debug, Clone, Copy)]
enum Arg { Reg(usize), Imm(i32) }
#[derive(Debug, Clone, Copy)]
enum Alu { Add, Sub, And, Or, Xor, Sll, Srl, Sra, Slt, Sltu, Mul }
#[derive(Debug, Clone, Copy)]
enum Cmp { Eq, Ne, Lt, Ge, Ltu, Geu }

fn reg(s: &str) -> Option<usize> {
    let abi = ["zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4", "t5", "t6"];
    abi.iter().position(|a| *a == s).or_else(|| (s == "fp").then_some(8)).or_else(|| s.strip_prefix('x')?.parse().ok().filter(|n| *n < 32))
}
fn int(s: &str) -> Option<i32> {
    let (neg, t) = s.strip_prefix('-').map_or((false, s), |t| (true, t));
    let v: i64 = if let Some(h) = t.strip_prefix("0x") { i64::from_str_radix(h, 16).ok()? } else { t.parse().ok()? };
    i32::try_from(if neg { -v } else { v }).ok().or_else(|| (!neg && v <= u32::MAX as i64).then_some(v as u32 as i32))
}

pub struct Code { ins: Vec<(I, usize)>, qubits: usize }
impl Code { pub fn qubits(&self) -> usize { self.qubits } }
/// Two passes: labels first, then instructions.
pub fn assemble(text: &str) -> Result<Code, String> {
    let mut lines: Vec<(usize, String)> = vec![];
    let mut labels: HashMap<String, usize> = HashMap::new();
    for (n, l) in text.lines().enumerate() {
        let mut l = l.split(['#', ';']).next().unwrap_or("").trim().to_string();
        while let Some((name, rest)) = l.clone().split_once(':') {
            if labels.insert(name.trim().to_string(), lines.len()).is_some() { return Err(format!("line {}: label '{}' is used twice", n + 1, name.trim())); }
            l = rest.trim().to_string();
        }
        if !l.is_empty() && !l.starts_with('.') { lines.push((n + 1, l)); }
    }
    if lines.len() > 4096 { return Err("the program is longer than 4096 instructions".into()); }
    let mut qubits = 1;
    let mut ins = vec![];
    for (n, l) in &lines {
        let (name, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let a: Vec<&str> = rest.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        let e = |m: &str| format!("line {n}: {m} in '{l}'");
        let get = |k: usize| a.get(k).copied().ok_or_else(|| e("missing operand"));
        let r = |k: usize| reg(get(k)?).ok_or_else(|| e("not a register"));
        let i = |k: usize| int(get(k)?).ok_or_else(|| e("not a number"));
        let lab = |k: usize| labels.get(get(k)?).copied().ok_or_else(|| e("unknown label"));
        let mem = |k: usize| -> Result<(i32, usize), String> { let (o, b) = get(k)?.strip_suffix(')').and_then(|s| s.split_once('(')).ok_or_else(|| e("expected offset(register)"))?; Ok((if o.is_empty() { 0 } else { int(o).ok_or_else(|| e("bad offset"))? }, reg(b).ok_or_else(|| e("not a register"))?)) };
        let mut q = |k: usize| -> Result<usize, String> { let v: usize = get(k)?.strip_prefix('q').and_then(|s| s.parse().ok()).filter(|v| *v < 8).ok_or_else(|| e("expected a qubit q0 to q7"))?; qubits = qubits.max(v + 1); Ok(v) };
        use std::f64::consts::PI;
        let alu = |s: &str| Some(match s { "add" => Alu::Add, "sub" => Alu::Sub, "and" => Alu::And, "or" => Alu::Or, "xor" => Alu::Xor, "sll" => Alu::Sll, "srl" => Alu::Srl, "sra" => Alu::Sra, "slt" => Alu::Slt, "sltu" => Alu::Sltu, "mul" => Alu::Mul, _ => return None });
        let cmp = |s: &str| Some(match s { "beq" => Cmp::Eq, "bne" => Cmp::Ne, "blt" => Cmp::Lt, "bge" => Cmp::Ge, "bltu" => Cmp::Ltu, "bgeu" => Cmp::Geu, _ => return None });
        let one = |q, angle, axis| I::Q(Op::R { q, angle, axis });
        let imm_name = match name { "sltiu" => Some("sltu"), _ => name.strip_suffix('i') };
        let x = if let Some(o) = alu(name) { I::Alu(r(0)?, r(1)?, Arg::Reg(r(2)?), o) }
        else if let Some(o) = imm_name.filter(|s| !["sub", "mul"].contains(s)).and_then(alu) { I::Alu(r(0)?, r(1)?, Arg::Imm(i(2)?), o) }
        else if let Some(c) = cmp(name) { I::Branch(r(0)?, r(1)?, c, lab(2)?) }
        else {
            match name {
                "li" => I::Alu(r(0)?, 0, Arg::Imm(i(1)?), Alu::Add),
                "lui" => I::Lui(r(0)?, i(1)?.wrapping_shl(12)),
                "mv" => I::Alu(r(0)?, r(1)?, Arg::Imm(0), Alu::Add),
                "nop" => I::Alu(0, 0, Arg::Imm(0), Alu::Add),
                "beqz" => I::Branch(r(0)?, 0, Cmp::Eq, lab(1)?),
                "bnez" => I::Branch(r(0)?, 0, Cmp::Ne, lab(1)?),
                "lw" => { let (o, b) = mem(1)?; I::Load(r(0)?, b, o) }
                "sw" => { let (o, b) = mem(1)?; I::Store(r(0)?, b, o) }
                "j" => I::Jal(0, lab(0)?),
                "jal" => if a.len() == 1 { I::Jal(1, lab(0)?) } else { I::Jal(r(0)?, lab(1)?) },
                "jalr" => { let (o, b) = mem(1)?; I::Jalr(r(0)?, b, o) }
                "ret" => I::Jalr(0, 1, 0),
                "ecall" | "ebreak" => I::Stop,
                "q.x" => one(q(0)?, PI, 0.0), "q.y" => one(q(0)?, PI, PI / 2.0), "q.sx" => one(q(0)?, PI / 2.0, 0.0),
                "q.h" => I::Q(Op::H { q: q(0)? }), "q.z" => I::Q(Op::Rz { q: q(0)?, angle: PI }), "q.reset" => I::Q(Op::Reset { q: q(0)? }),
                "q.cx" => I::Q(Op::Cx { a: q(0)?, b: q(1)? }), "q.cz" => I::Q(Op::Cz { a: q(0)?, b: q(1)? }),
                "q.meas" => I::Meas(r(0)?, q(1)?),
                "q.wait" => I::Wait(match reg(get(0)?) { Some(r) => Arg::Reg(r), None => Arg::Imm(i(0)?) }),
                "q.time" => I::Time(r(0)?),
                _ => return Err(e("unknown instruction")),
            }
        };
        if let I::Q(Op::Cx { a, b } | Op::Cz { a, b }) = x { if a == b { return Err(e("needs two different qubits")); } }
        ins.push((x, *n));
    }
    if ins.is_empty() { return Err("the program is empty".into()); }
    Ok(Code { ins, qubits })
}

#[derive(Debug, Clone, Serialize)]
pub struct Event { pub start_s: f64, pub seconds: f64, pub what: String, pub line: usize }
#[derive(Debug, Clone, Serialize)]
pub struct Finish {
    pub shots: usize,
    /// Value of a0 at the end and how often it came up.
    pub results: Vec<(i32, usize)>,
    pub average_s: f64,
    pub instructions: u64,
    /// Time from the end of a measurement to the start of the next pulse, averaged over all such pairs.
    pub reaction_s: Option<f64>,
    /// Pulses and core activity of the first shot.
    pub trace: Vec<Event>,
    pub registers: Vec<(String, i32)>,
}
const LIMIT: u64 = 200_000;

pub fn run(code: &Code, noise: &Noise, clock_hz: f64, shots: usize, seed: u64) -> Result<Finish, String> {
    let n = code.qubits;
    if noise.qubits.len() < n { return Err(format!("the program uses {n} qubits, but only {} are available", noise.qubits.len())); }
    let tick = 1.0 / clock_hz;
    let mut results: HashMap<i32, usize> = HashMap::new();
    let (mut total, mut count, mut react, mut reacts) = (0.0, 0u64, 0.0, 0usize);
    let mut trace = vec![];
    let mut last = vec![];
    for shot in 0..shots {
        let mut live = Live::new(noise, n, seed.wrapping_add(shot as u64));
        let mut x = [0i32; 32];
        let mut mem = vec![0i32; 1024];
        let (mut pc, mut t, mut steps) = (0usize, 0.0f64, 0u64);
        let mut free = vec![0.0f64; n];
        let mut seen: Option<f64> = None;
        loop {
            let Some((ins, line)) = code.ins.get(pc).copied() else { break };
            steps += 1;
            if steps > LIMIT { return Err(format!("no end after {LIMIT} instructions; is there an endless loop near line {line}?")); }
            pc += 1;
            let mut cycles = 1.0;
            let mut set = None;
            let value = |a: Arg, x: &[i32; 32]| match a { Arg::Reg(r) => x[r], Arg::Imm(i) => i };
            let word = |b: i32, o: i32| -> Result<usize, String> { let a = b.wrapping_add(o); if a < 0 || a % 4 != 0 || a >= 4096 { Err(format!("line {line}: address {a} is outside the 4 KiB memory or not a multiple of 4")) } else { Ok(a as usize / 4) } };
            match ins {
                I::Alu(rd, a, b, o) => { let (a, b) = (x[a], value(b, &x)); let s = b as u32 & 31; set = Some((rd, match o { Alu::Add => a.wrapping_add(b), Alu::Sub => a.wrapping_sub(b), Alu::And => a & b, Alu::Or => a | b, Alu::Xor => a ^ b, Alu::Sll => a << s, Alu::Srl => (a as u32 >> s) as i32, Alu::Sra => a >> s, Alu::Slt => (a < b) as i32, Alu::Sltu => ((a as u32) < b as u32) as i32, Alu::Mul => { cycles = 3.0; a.wrapping_mul(b) } })); }
                I::Lui(rd, v) => set = Some((rd, v)),
                I::Load(rd, b, o) => { cycles = 2.0; set = Some((rd, mem[word(x[b], o)?])); }
                I::Store(r, b, o) => mem[word(x[b], o)?] = x[r],
                I::Branch(a, b, c, to) => { let (a, b) = (x[a], x[b]); if match c { Cmp::Eq => a == b, Cmp::Ne => a != b, Cmp::Lt => a < b, Cmp::Ge => a >= b, Cmp::Ltu => (a as u32) < b as u32, Cmp::Geu => a as u32 >= b as u32 } { pc = to; cycles = 3.0; } }
                I::Jal(rd, to) => { set = Some((rd, pc as i32 * 4)); pc = to; cycles = 3.0; }
                I::Jalr(rd, b, o) => { let to = x[b].wrapping_add(o); set = Some((rd, pc as i32 * 4)); pc = usize::try_from(to / 4).unwrap_or(usize::MAX); cycles = 3.0; }
                I::Q(op) => {
                    let q = op.qubits();
                    let start = q.iter().map(|q| free[*q]).fold(t, f64::max);
                    if let Some(s) = seen.take() { if !matches!(op, Op::Rz { .. }) { react += start - s; reacts += 1; } }
                    let d = live.play(&op, start)?;
                    q.iter().for_each(|q| free[*q] = start + d);
                    if shot == 0 && trace.len() < 400 { trace.push(Event { start_s: start, seconds: d, what: name(&op), line }); }
                }
                I::Meas(rd, q) => {
                    let start = t.max(free[q]);
                    let (one, d) = live.measure(q, start);
                    free[q] = start + d;
                    // the core waits for the result
                    t = start + d;
                    seen = Some(t);
                    if shot == 0 && trace.len() < 400 { trace.push(Event { start_s: start, seconds: d, what: format!("measure q{q} = {}", one as u8), line }); }
                    set = Some((rd, one as i32));
                }
                I::Wait(a) => cycles = value(a, &x).max(0) as f64,
                I::Time(rd) => set = Some((rd, (t / tick) as i64 as i32)),
                I::Stop => break,
            }
            if let Some((r, v)) = set { if r != 0 { x[r] = v; } }
            t += cycles * tick;
        }
        total += free.iter().cloned().fold(t, f64::max);
        count += steps;
        *results.entry(x[10]).or_default() += 1;
        if shot == 0 { last = x.iter().enumerate().filter(|(_, v)| **v != 0).map(|(i, v)| (format!("x{i}"), *v)).collect(); }
    }
    let mut results: Vec<(i32, usize)> = results.into_iter().collect();
    results.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    results.truncate(64);
    Ok(Finish { shots, results, average_s: total / shots as f64, instructions: count / shots as u64, reaction_s: (reacts > 0).then(|| react / reacts as f64), trace, registers: last })
}
fn name(o: &Op) -> String {
    match *o {
        Op::R { q, angle, axis } => format!("{} q{q}", if angle < 2.0 { "sx" } else if axis == 0.0 { "x" } else { "y" }),
        Op::Rz { q, .. } => format!("z q{q}"), Op::H { q } => format!("h q{q}"), Op::Reset { q } => format!("reset q{q}"),
        Op::Cx { a, b } => format!("cx q{a}, q{b}"), Op::Cz { a, b } => format!("cz q{a}, q{b}"), _ => "pulse".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chip_physics::emulate::{PairNoise, QubitNoise};
    fn noise(p1: f64) -> Noise {
        let q = QubitNoise { t1: 1e3, t2: 1e3, t2_star: 1e3, p1, gate1_s: 30e-9, gate1_error: 0.0, readout_s: 600e-9, readout_error: 0.0, reset_error: p1 };
        Noise { qubits: vec![q; 3], pairs: [((0, 1), PairNoise { seconds: 100e-9, error: 0.0 }), ((1, 2), PairNoise { seconds: 100e-9, error: 0.0 })].into() }
    }
    #[test]
    fn integer_programs() {
        // sum of squares 1..10 through memory and a function call
        let c = assemble("li s0, 10\nli a0, 0\nloop: mv a1, s0\n jal square\n add a0, a0, a2\n addi s0, s0, -1\n bnez s0, loop\n sw a0, 8(zero)\n lw a0, 8(zero)\n ecall\nsquare: mul a2, a1, a1\n ret").unwrap();
        assert_eq!(run(&c, &noise(0.0), 1e9, 1, 1).unwrap().results, vec![(385, 1)]);
        let c = assemble("li a0, -8\nsrai a0, a0, 1\nsltiu t0, a0, 5\nslt t1, a0, zero\nslli t1, t1, 4\nor a0, t0, t1").unwrap();
        assert_eq!(run(&c, &noise(0.0), 1e9, 1, 1).unwrap().results[0].0, 16);
        for (bad, says) in [("foo a0", "unknown instruction"), ("addi a0, a1", "missing operand"), ("j nowhere", "unknown label"), ("q.x q9", "q0 to q7"), ("", "empty")] { let e = assemble(bad).err().unwrap(); assert!(e.contains(says), "{e}"); }
        assert!(run(&assemble("a: j a").unwrap(), &noise(0.0), 1e9, 1, 1).err().unwrap().contains("endless"));
        assert!(run(&assemble("lw a0, 5000(zero)").unwrap(), &noise(0.0), 1e9, 1, 1).is_err());
    }
    #[test]
    fn active_reset_reacts_within_a_few_cycles() {
        // qubits that start excited half the time end in 0
        let c = assemble("again: q.meas t0, q0\n beqz t0, done\n q.x q0\n j again\ndone: q.meas a0, q0\n ecall").unwrap();
        let r = run(&c, &noise(0.5), 200e6, 400, 7).unwrap();
        assert_eq!(r.results, vec![(0, 400)]);
        // the branch costs one cycle and the pulse starts on the next: 5 ns to 10 ns at 200 MHz
        let t = r.reaction_s.unwrap();
        assert!(t > 4e-9 && t < 21e-9, "{t}");
        let bell = assemble("q.h q0\nq.cx q0, q1\nq.meas t0, q0\nq.meas t1, q1\nxor a0, t0, t1").unwrap();
        assert_eq!(run(&bell, &noise(0.0), 200e6, 200, 3).unwrap().results, vec![(0, 200)]);
        assert!(run(&assemble("q.cx q0, q2").unwrap(), &noise(0.0), 1e9, 1, 1).err().unwrap().contains("not connected"));
    }
}
