//! Finds an arrangement of qubits that suits a program: qubits that interact often become neighbours.
use crate::templates;
use chip_core::Design;
use chip_physics::emulate::{self, Program};
use chip_physics::math::Rng;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_QUBITS: usize = 200;
type Site = (usize, usize);

#[derive(Debug, Clone, Serialize)]
pub struct Arrangement {
    pub design: Design,
    pub qubits: usize,
    pub two_qubit_gates: usize,
    /// Pairs of program qubits that interact, and how often.
    pub pairs: Vec<(usize, usize, usize)>,
    /// Row and column of each program qubit. Program qubit k sits on the component Q(k+1).
    pub places: Vec<Site>,
    pub couplings: usize,
    /// Swaps the program needs here, and on a square lattice numbered row by row.
    pub swaps: usize,
    pub swaps_plain_grid: usize,
}

fn weights(p: &Program) -> BTreeMap<(usize, usize), usize> {
    let mut w = BTreeMap::new();
    for o in &p.ops { if let [a, b] = o.qubits()[..] { *w.entry((a.min(b), a.max(b))).or_insert(0) += 1; } }
    w
}
fn swaps(p: &Program, n: usize, edges: &[(usize, usize)]) -> Option<usize> {
    let mut near = vec![vec![]; n];
    for &(a, b) in edges { near[a].push(b); near[b].push(a); }
    emulate::route(p, &near).ok().map(|r| r.1)
}
fn touching(s: &[Site]) -> Vec<(usize, usize)> {
    let at: BTreeMap<Site, usize> = s.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    s.iter().enumerate().flat_map(|(i, &(r, c))| [at.get(&(r, c + 1)), at.get(&(r + 1, c))].into_iter().flatten().map(move |&j| (i.min(j), i.max(j)))).collect()
}

/// Simulated annealing on a square patch with some free places. The same seed always gives the same result.
fn anneal(n: usize, near: &[Vec<(usize, f64)>], seed: u64) -> Vec<Site> {
    let side = (n as f64).sqrt().ceil() as usize + 1;
    let mut rng = Rng(seed);
    // who sits where; numbers from n upwards are free places
    let mut who: Vec<usize> = (0..side * side).collect();
    if seed > 1 { for i in (1..who.len()).rev() { who.swap(i, ((rng.uniform() * (i + 1) as f64) as usize).min(i)); } }
    let mut at = vec![0; side * side];
    for (s, &q) in who.iter().enumerate() { at[q] = s; }
    let mid = (side as f64 - 1.0) / 2.0;
    let far = |a: usize, b: usize| (a / side).abs_diff(b / side) + (a % side).abs_diff(b % side);
    let cost = |q: usize, at: &[usize]| -> f64 {
        if q >= n { return 0.0; }
        // staying near the middle keeps the chip small
        let centre = 0.02 * (((at[q] / side) as f64 - mid).abs() + ((at[q] % side) as f64 - mid).abs());
        centre + near[q].iter().map(|&(o, w)| w * (far(at[q], at[o]) as f64 - 1.0)).sum::<f64>()
    };
    let steps = 4000 * n;
    let heavy = near.iter().flatten().map(|x| x.1).fold(1.0, f64::max);
    for k in 0..steps {
        let t = 2.0 * heavy * (0.005f64).powf(k as f64 / steps as f64);
        let (a, b) = ((rng.uniform() * n as f64) as usize % n, (rng.uniform() * who.len() as f64) as usize % (side * side));
        let (sa, qb) = (at[a], who[b]);
        if qb == a { continue; }
        let before = cost(a, &at) + cost(qb, &at);
        at[a] = b;
        at[qb] = sa;
        if cost(a, &at) + cost(qb, &at) - before > -t * rng.uniform().max(1e-300).ln() { at[a] = sa; at[qb] = b; } else { who[b] = a; who[sa] = qb; }
    }
    let (r0, c0) = ((0..n).map(|q| at[q] / side).min().unwrap_or(0), (0..n).map(|q| at[q] % side).min().unwrap_or(0));
    (0..n).map(|q| (at[q] / side - r0, at[q] % side - c0)).collect()
}

/// A complete design made for one program.
pub fn arrange(id: &str, name: &str, text: &str, tunable: bool) -> Result<Arrangement, String> {
    let p = emulate::parse_up_to(text, MAX_QUBITS)?;
    let n = p.qubits;
    if n == 0 { return Err("the program declares no qubits".into()); }
    let w = weights(&p);
    let mut near = vec![vec![]; n];
    for (&(a, b), &k) in &w { near[a].push((b, k as f64)); near[b].push((a, k as f64)); }
    let plain = swaps(&p, n, &templates::edges_of(templates::Lattice::Grid, n)).ok_or("the program cannot run on a square lattice")?;
    let tries: Vec<Vec<Site>> = (1..=8u64).into_par_iter().map(|s| anneal(n, &near, s)).collect();
    let all: Vec<(usize, usize, Vec<Site>, Vec<(usize, usize)>)> = tries.into_par_iter().filter_map(|s| {
        let full = touching(&s);
        let count = swaps(&p, n, &full)?;
        // a coupling that no gate uses only adds unwanted interaction, so leave it out if the program stays as short
        let used: Vec<(usize, usize)> = full.iter().filter(|e| w.contains_key(e)).copied().collect();
        let edges = if swaps(&p, n, &used) == Some(count) { used } else { full };
        let area = (s.iter().map(|x| x.0).max()? + 1) * (s.iter().map(|x| x.1).max()? + 1);
        Some((count, area, s, edges))
    }).collect();
    let (count, _, places, edges) = all.into_iter().min_by_key(|x| (x.0, x.1)).ok_or("no arrangement was found that connects all qubits of the program")?;
    let design = templates::from_places(id, name, &places, &edges, tunable).map_err(|e| e.to_string())?;
    debug_assert_eq!(places.iter().collect::<BTreeSet<_>>().len(), n);
    Ok(Arrangement { design, qubits: n, two_qubit_gates: w.values().sum(), pairs: w.into_iter().map(|((a, b), k)| (a, b, k)).collect(), places, couplings: edges.len(), swaps: count, swaps_plain_grid: plain })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn program(n: usize, pairs: &[(usize, usize)]) -> String { format!("qubit[{n}] q;\n{}", pairs.iter().map(|(a, b)| format!("cx q[{a}],q[{b}];\n")).collect::<String>()) }
    #[test]
    fn known_graphs_need_no_swaps() {
        // a ring numbered so that neighbours are far apart on a plain lattice
        let ring: Vec<(usize, usize)> = (0..8).map(|i| ((i * 3) % 8, (i * 3 + 3) % 8)).collect();
        let a = arrange("r", "R", &program(8, &ring), false).unwrap();
        assert!(a.swaps == 0 && a.swaps_plain_grid > 0 && a.couplings == 8, "{} {} {}", a.swaps, a.swaps_plain_grid, a.couplings);
        // a chain of 30 in a scrambled order fits into a square patch
        let chain: Vec<(usize, usize)> = (0..29).map(|i| ((i * 7) % 30, (i * 7 + 7) % 30)).collect();
        let b = arrange("c", "C", &program(30, &chain), false).unwrap();
        assert!(b.swaps * 4 < b.swaps_plain_grid, "{} {}", b.swaps, b.swaps_plain_grid);
        // one hub with five partners cannot be done on a square lattice without swaps
        let s = arrange("s", "S", &program(6, &[(0, 1), (0, 2), (0, 3), (0, 4), (0, 5)]), false).unwrap();
        assert!(s.swaps >= 1);
        assert_eq!(arrange("r", "R", &program(8, &ring), false).unwrap().design.digest(), a.design.digest());
    }
    #[test]
    fn program_qubits_keep_their_numbers() {
        let a = arrange("t", "T", &program(5, &[(0, 4), (4, 1), (1, 3), (3, 2)]), true).unwrap();
        for w in a.design.wires.iter().filter(|w| w.id.starts_with("wc")) {
            let q = |s: &str| s[1..].parse::<usize>().unwrap() - 1;
            let (x, y) = (q(&w.a.c), q(&w.b.c));
            assert!(a.pairs.iter().any(|p| (p.0, p.1) == (x.min(y), x.max(y))));
        }
        assert!(arrange("e", "E", "qubit[201] q; x q[0];", false).is_err() && arrange("e", "E", "", false).is_err());
    }
}
