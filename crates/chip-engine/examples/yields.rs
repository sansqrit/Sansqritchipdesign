//! Collision-free yield of the lattice templates against size, for a given scatter.
//! Usage: yields [anharmonicity in MHz, default -330] [scatter in MHz, default 14]
use chip_engine::templates::{assign_frequencies, edges_of, Lattice};
use chip_physics::system::collision_yield;

fn main() {
    let a: Vec<f64> = std::env::args().skip(1).filter_map(|x| x.parse().ok()).collect();
    let (al, s) = (a.first().copied().unwrap_or(-330.0) * 1e6, a.get(1).copied().unwrap_or(14.0) * 1e6);
    for k in [Lattice::Chain, Lattice::Grid, Lattice::HeavySquare, Lattice::HeavyHex] {
        for n in [5, 23, 65, 127, 400, 1000] {
            let e = edges_of(k, n);
            let alpha = vec![al; n];
            let t = std::time::Instant::now();
            let (f, m) = assign_frequencies(n, &e, &alpha, 5.05e9);
            let took = t.elapsed();
            let y = collision_yield(&f, &alpha, &e, s / 5.05e9, 4000, 1);
            let mut levels: Vec<i64> = f.iter().map(|x| (x / 1e6).round() as i64).collect();
            levels.sort();
            levels.dedup();
            println!("{:<12} {n:>5} qubits: yield {:>6.2} %  margin {:>5.1} MHz  levels {levels:?}  ({took:.0?})", format!("{k:?}"), 100.0 * y.fraction, m / 1e6);
        }
    }
}