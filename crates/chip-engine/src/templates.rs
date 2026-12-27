//! Complete, routed starting points for any number of qubits.
use chip_core::{bad, Component, Design, Kind, PinRef, Result, Wire};
use chip_physics::system::{worst_margin, worst_scaled_margin};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lattice {
    Chain,
    Grid,
    HeavySquare,
    HeavyHex,
}

/// Lowest class for each listed qubit that differs from the classes of its `rivals`, breadth first.
fn greedy(n: usize, near: &[Vec<usize>], who: impl Fn(usize) -> bool, rivals: impl Fn(usize) -> Vec<usize>, class: &mut [usize]) {
    let mut seen = vec![false; n];
    for start in 0..n {
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            if std::mem::replace(&mut seen[i], true) { continue; }
            if who(i) {
                let taken: Vec<usize> = rivals(i).into_iter().filter(|&j| j != i).map(|j| class[j]).collect();
                class[i] = (0..).find(|c| !taken.contains(c)).unwrap();
            }
            queue.extend(near[i].iter().filter(|&&j| !seen[j]));
        }
    }
}

/// Ways to share few frequencies among the qubits. In a graph with two sides, one side can be all controls at a single
/// frequency; then only targets that share a control must differ (Hertzberg et al. 2021 on heavy hexagons).
/// Otherwise all qubits within two steps of each other differ, which works for any graph.
fn patterns(n: usize, near: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let two_steps = |i: usize| -> Vec<usize> { near[i].iter().flat_map(|&j| near[j].iter().copied()).collect() };
    let mut any = vec![usize::MAX; n];
    greedy(n, near, |_| true, |i| { let mut r = two_steps(i); r.extend(&near[i]); r }, &mut any);
    let mut out = vec![any];
    let mut side = vec![usize::MAX; n];
    greedy(n, near, |_| true, |i| near[i].clone(), &mut side);
    if side.iter().all(|&s| s < 2) {
        for control in 0..2 {
            let mut c = vec![usize::MAX; n];
            greedy(n, near, |i| side[i] != control, two_steps, &mut c);
            let top = c.iter().filter(|&&x| x != usize::MAX).max().map_or(0, |m| m + 1);
            c.iter_mut().filter(|x| **x == usize::MAX).for_each(|x| *x = top);
            out.push(c);
        }
    }
    out
}

/// Give every qubit a frequency around `centre` that stays as far as possible from the collision conditions.
/// Returns the frequencies and the smallest margin in Hz. Works for any coupling graph.
pub fn assign_frequencies(n: usize, edges: &[(usize, usize)], alpha: &[f64], centre: f64) -> (Vec<f64>, f64) {
    let mut near = vec![vec![]; n];
    for &(a, b) in edges {
        near[a].push(b);
        near[b].push(a);
    }
    let mean = alpha.iter().sum::<f64>() / n.max(1) as f64;
    let mut best = (vec![centre; n], f64::NEG_INFINITY);
    for class in patterns(n, &near) {
        let k = class.iter().max().map_or(1, |m| m + 1);
        // the conditions only see a qubit and its neighbours, so one star per distinct neighbourhood stands for the whole chip
        let stars: std::collections::BTreeSet<Vec<usize>> = (0..n).map(|i| { let mut s: Vec<usize> = near[i].iter().map(|&j| class[j]).collect(); s.sort(); s.insert(0, class[i]); s }).collect();
        let (mut who, mut star_edges): (Vec<usize>, Vec<(usize, usize)>) = (vec![], vec![]);
        for s in &stars {
            let hub = who.len();
            who.extend(s);
            star_edges.extend((1..s.len()).map(|j| (hub, hub + j)));
        }
        let a = vec![mean; who.len()];
        let score = |level: &[f64]| worst_scaled_margin(&who.iter().map(|&c| centre + level[c]).collect::<Vec<_>>(), &a, &star_edges);
        let mut tries: Vec<Vec<f64>> = vec![];
        for step in [30.0, 50.0, 70.0, 90.0] {
            // every order of the classes while there are few of them, rotations beyond
            fn orders(k: usize) -> Vec<Vec<usize>> {
                if k > 5 { return (0..k).map(|r| (0..k).map(|c| (c * 2 + r) % k).collect()).collect(); }
                if k == 0 { return vec![vec![]]; }
                orders(k - 1).into_iter().flat_map(|o| (0..k).map(move |i| { let mut p = o.clone(); p.insert(i, k - 1); p })).collect()
            }
            tries.extend(orders(k).into_iter().map(|o| o.iter().map(|&c| c as f64 * step * 1e6).collect()));
        }
        // improve one or two frequencies at a time, in shrinking steps, from the most promising starts
        let mut tries: Vec<(f64, Vec<f64>)> = tries.into_iter().map(|x| (score(&x), x)).collect();
        tries.sort_by(|p, q| q.0.total_cmp(&p.0));
        tries.truncate(120);
        let found = tries.into_par_iter().map(|(_, mut x)| {
            let mut s = score(&x);
            for step in [40e6, 20e6, 10e6, 5e6, 2e6, 1e6] {
                for _ in 0..40 {
                    let mut moved = false;
                    for i in 0..k {
                        for j in i..k {
                            for (u, v) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                                let mut y = x.clone();
                                y[i] += u * step;
                                if j != i { y[j] += v * step; }
                                let t = score(&y);
                                if t > s + 1.0 { x = y; s = t; moved = true; }
                            }
                        }
                    }
                    if !moved { break; }
                }
            }
            (x, s)
        }).max_by(|p, q| p.1.total_cmp(&q.1)).unwrap().0;
        let mid = (found.iter().cloned().fold(f64::MAX, f64::min) + found.iter().cloned().fold(f64::MIN, f64::max)) / 2.0;
        let f: Vec<f64> = class.iter().map(|&c| ((centre + found[c] - mid) / 1e6).round() * 1e6).collect();
        let m = worst_scaled_margin(&f, alpha, edges);
        if m > best.1 { best = (f, m); }
    }
    let m = worst_margin(&best.0, alpha, edges);
    (best.0, m)
}
fn comp(id: String, kind: Kind, x: f64, y: f64, rot: i32, params: &[(&str, f64)]) -> Component {
    Component { id, kind, x, y, rot, shape: None, params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect::<BTreeMap<_, _>>() }
}

pub const PX: f64 = 1000.0;
const PY: f64 = 1660.0;
/// Feedline height above its qubit row; the resonator hangs 27 um (line, two gaps, 5 um ground strip) below it.
const YF: f64 = 960.0;

/// Sites (row, column) and couplings of the first `n` qubits of a lattice.
fn graph(kind: Lattice, n: usize) -> (Vec<(usize, usize)>, Vec<(usize, usize)>, usize) {
    let cols = match kind { Lattice::Chain => n, _ => (n as f64).sqrt().ceil() as usize };
    let keep = |r: usize, c: usize| match kind {
        Lattice::HeavySquare => !(r % 2 == 1 && c % 2 == 1),
        Lattice::HeavyHex => r % 2 == 0 || c % 4 == if r % 4 == 1 { 0 } else { 2 },
        _ => true,
    };
    // the heavy lattices drop sites, so widen until the count fits a roughly square patch
    let cols = match kind {
        Lattice::HeavySquare => ((n as f64 / 0.75).sqrt().ceil() as usize).max(2),
        Lattice::HeavyHex => ((n as f64 / 0.625).sqrt().ceil() as usize).max(3),
        _ => cols,
    };
    let mut sites: Vec<(usize, usize)> = vec![];
    let mut r = 0;
    while sites.len() < n {
        for c in 0..cols {
            if sites.len() < n && keep(r, c) {
                sites.push((r, c));
            }
        }
        r += 1;
    }
    let edges = neighbours(&sites);
    (sites, edges, cols)
}
/// Couplings between sites that touch in a row or column.
fn neighbours(sites: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let at = |r: usize, c: usize| sites.iter().position(|s| *s == (r, c));
    let mut edges = vec![];
    for (i, &(r, c)) in sites.iter().enumerate() {
        if let Some(j) = at(r, c + 1) { edges.push((i, j)); }
        if let Some(j) = at(r + 1, c) { edges.push((i, j)); }
    }
    edges
}
pub fn edges_of(kind: Lattice, n: usize) -> Vec<(usize, usize)> { graph(kind, n).1 }

pub fn lattice(id: &str, name: &str, kind: Lattice, n: usize, tunable: bool) -> Result<Design> {
    if !(1..=2000).contains(&n) {
        return bad("the number of qubits must be between 1 and 2000");
    }
    let (sites, edges, cols) = graph(kind, n);
    // a short chain is wire-bonded from the die edge, which needs margins; every other chip is wired through bumps only
    draw(id, name, &sites, &edges, cols, kind != Lattice::Chain || n > 8, tunable, &|i| i)
}
/// Qubits at chosen (row, column) places, sorted by row. Places that touch are coupled.
pub fn from_sites(id: &str, name: &str, sites: &[(usize, usize)], tunable: bool) -> Result<Design> {
    let cols = sites.iter().map(|s| s.1 + 1).max().unwrap_or(0);
    if sites.is_empty() || sites.len() > 2000 || !sites.windows(2).all(|w| w[0] < w[1]) { return bad("give 1 to 2000 different places, sorted by row and column"); }
    draw(id, name, sites, &neighbours(sites), cols, true, tunable, &|i| i)
}
/// Qubit k at the (row, column) `places[k]`, called Q(k+1), with the given couplings between touching places.
pub fn from_places(id: &str, name: &str, places: &[(usize, usize)], edges: &[(usize, usize)], tunable: bool) -> Result<Design> {
    if places.is_empty() || places.len() > 2000 { return bad("give 1 to 2000 places"); }
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by_key(|&k| places[k]);
    let sites: Vec<(usize, usize)> = order.iter().map(|&k| places[k]).collect();
    let mut at = vec![0; places.len()];
    for (i, &k) in order.iter().enumerate() { at[k] = i; }
    let mut e: Vec<(usize, usize)> = edges.iter().map(|&(a, b)| (at[a].min(at[b]), at[a].max(at[b]))).collect();
    e.sort();
    if sites.windows(2).any(|w| w[0] == w[1]) || e.iter().any(|x| !neighbours(&sites).contains(x)) { return bad("two qubits share a place, or a coupling joins places that do not touch"); }
    draw(id, name, &sites, &e, sites.iter().map(|s| s.1 + 1).max().unwrap(), true, tunable, &|i| order[i])
}
/// `label` gives the number of the qubit on each site.
#[allow(clippy::too_many_arguments)]
fn draw(id: &str, name: &str, sites: &[(usize, usize)], edges: &[(usize, usize)], cols: usize, bumps: bool, tunable: bool, label: &dyn Fn(usize) -> usize) -> Result<Design> {
    let n = sites.len();
    let rows = sites.last().unwrap().0 + 1;
    let side = if bumps { 700.0 } else { 1050.0 };
    let bottom = if bumps { 900.0 } else { 1250.0 };
    let (x0, y0) = (side + 350.0, bottom);
    let width = x0 + (cols - 1) as f64 * PX + side + 700.0;
    let height = y0 + (rows - 1) as f64 * PY + YF + 600.0;
    let mut d = Design::blank(id, name, width.max(4000.0).ceil(), height.max(3000.0).ceil());
    let (freq, _) = assign_frequencies(n, edges, &vec![-230e6; n], 5.0e9);
    let w = |id: String, a: (&str, &str), b: (&str, &str)| Wire { id, a: PinRef { c: a.0.into(), p: a.1.into() }, b: PinRef { c: b.0.into(), p: b.1.into() }, path: vec![] };
    let qid = |i: usize| format!("Q{}", label(i) + 1);
    for r in 0..rows {
        let row: Vec<usize> = (0..n).filter(|&i| sites[i].0 == r).collect();
        for (s, group) in row.chunks(8).enumerate() {
            let xs: Vec<f64> = group.iter().map(|&i| x0 + sites[i].1 as f64 * PX).collect();
            let y = y0 + r as f64 * PY + YF;
            let (a, b) = (xs[0] + 40.0, xs[xs.len() - 1] + 700.0);
            let f = format!("F{}_{}", r + 1, s + 1);
            d.components.push(comp(f.clone(), Kind::Feedline, (a + b) / 2.0, y, 0, &[("length", b - a)]));
            for (k, (px, pin)) in [(a, "a"), (b, "b")].iter().enumerate() {
                let l = format!("{f}{}", if k == 0 { "in" } else { "out" });
                let c = if !bumps {
                    let x = if k == 0 { 480.0 } else { d.die.width - 480.0 };
                    comp(l.clone(), Kind::Launchpad, x, y, if k == 0 { 0 } else { 180 }, &[])
                } else {
                    comp(l.clone(), Kind::Bump, px + if k == 0 { -100.0 } else { 100.0 }, y, if k == 0 { 0 } else { 180 }, &[])
                };
                d.components.push(c);
                d.wires.push(w(format!("w{l}"), (&f, pin), (&l, "c")));
            }
            for (k, &i) in group.iter().enumerate() {
                let x = xs[k];
                let yq = y0 + r as f64 * PY;
                let mut p = vec![("f01_ghz", (freq[i] / 1e6).round() / 1e3)];
                if tunable { p.push(("tunable", 1.0)); }
                d.components.push(comp(qid(i), Kind::Xmon, x, yq, 0, &p));
                // spread readout tones over 700 MHz, neighbours far apart
                let order = [0, 4, 1, 5, 2, 6, 3, 7][k];
                let fr = 6.7 + 0.1 * order as f64;
                d.components.push(comp(format!("R{}", label(i) + 1), Kind::Resonator, x + 385.0, y - 27.0, 0, &[("f_ghz", (fr * 1e3).round() / 1e3)]));
                d.wires.push(w(format!("wr{}", label(i) + 1), (&qid(i), "ro"), (&format!("R{}", label(i) + 1), "q")));
                let mut control = |tag: &str, pin: &str, dx: f64| {
                    let l = format!("{tag}{}", label(i) + 1);
                    let c = if bumps { comp(l.clone(), Kind::Bump, x + dx, yq - 420.0, 90, &[]) } else { comp(l.clone(), Kind::Launchpad, x + dx * 2.8, 480.0, 90, &[]) };
                    d.components.push(c);
                    d.wires.push(w(format!("w{l}"), (&l, "c"), (&qid(i), pin)));
                };
                control("D", "drive", if bumps { -117.0 } else { -80.0 });
                if tunable { control("Z", "flux", if bumps { 140.0 } else { 80.0 }); }
            }
        }
    }
    for (k, &(i, j)) in edges.iter().enumerate() {
        let (a, b) = if sites[i].0 == sites[j].0 { ("e", "w") } else { ("n", "s") };
        d.wires.push(w(format!("wc{}", k + 1), (&qid(i), a), (&qid(j), b)));
    }
    d.validate()?;
    Ok(d)
}

/// Give the qubits of an existing design new target frequencies around `centre` (Hz). Returns the smallest distance
/// to a collision condition.
pub fn assign(d: &mut Design, centre: f64, l: &chip_layout::Layout) -> f64 {
    let ids: Vec<String> = l.qubits.iter().filter(|q| q.kind.is_qubit()).map(|q| q.id.clone()).collect();
    let at = |s: &str| ids.iter().position(|x| x == s);
    let edges: Vec<(usize, usize)> = l.wires.iter().filter(|w| w.role == chip_layout::Role::Coupler).filter_map(|w| Some((at(&w.a.c)?, at(&w.b.c)?))).collect();
    let alpha: Vec<f64> = l.qubits.iter().filter(|q| q.kind.is_qubit()).map(|q| chip_physics::qubit::spectrum(q.ej_hz, q.ec_hz).alpha).collect();
    let (f, margin) = assign_frequencies(ids.len(), &edges, &alpha, centre);
    for c in d.components.iter_mut() {
        if let Some(i) = at(&c.id) { c.params.insert("f01_ghz".into(), (f[i] / 1e6).round() / 1e3); }
    }
    if margin.is_finite() { margin } else { 0.0 }
}