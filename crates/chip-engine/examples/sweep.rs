//! Builds the lattice templates over many sizes and prints every size that is not free of errors.
//! Usage: sweep [largest qubit count, default 130] [step, default 3]. Add "full" to run all rule checks as well.
use chip_core::Pdk;
use chip_engine::templates::{lattice, Lattice};
use rayon::prelude::*;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: usize| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    let (max, step, full) = (num(0, 130), num(1, 3), a.iter().any(|x| x == "full"));
    let p = Pdk::demo();
    let mut jobs = vec![];
    for k in [Lattice::Chain, Lattice::Grid, Lattice::HeavySquare, Lattice::HeavyHex] {
        for t in [false, true] { for n in (1..=max).step_by(step) { jobs.push((k, n, t)); } }
    }
    let bad: Vec<String> = jobs.par_iter().filter_map(|&(k, n, t)| {
        let d = lattice("t", "T", k, n, t).unwrap();
        let l = match chip_layout::elaborate(&d, &p) { Ok(l) => l, Err(e) => return Some(format!("{k:?} {n} {t}: {e}")) };
        let issues = if full { chip_verify::verify(&d, &p, &l).issues } else { l.issues };
        issues.first().map(|i| format!("{k:?} {n} tunable={t}: {} findings, first {} {} at {:?}", issues.len(), i.rule, i.message, i.at))
    }).collect();
    println!("{} designs built, {} with findings", jobs.len(), bad.len());
    bad.iter().for_each(|b| println!("{b}"));
}
