//! Coupled-system models: readout, bus coupling, residual ZZ, loss channels, frequency collisions, yield, feedline trace.
use crate::{math, E, HBAR, KB, PI};
use serde::Serialize;

pub fn g_capacitive(cc: f64, c1: f64, c2: f64, f1: f64, f2: f64) -> f64 {
    0.5 * cc / (c1 * c2).sqrt() * (f1 * f2).sqrt()
}
/// Exchange coupling J (Hz) through "coupling capacitor, line, coupling capacitor", from the transfer admittance.
pub fn bus_j(cc1: f64, cc2: f64, z0: f64, v: f64, len: f64, c1: f64, c2: f64, f1: f64, f2: f64) -> f64 {
    let ceff = |f: f64| {
        let w = 2.0 * PI * f;
        let th = w * len / v;
        // B element of the cascade is -j * b; Y12 = -1/B, so the equivalent coupling capacitance is 1/(w b)
        let b = th.cos() * (1.0 / (w * cc1) + 1.0 / (w * cc2)) + th.sin() / (w * w * cc1 * cc2 * z0) - z0 * th.sin();
        1.0 / (w * b)
    };
    0.5 * (f1 * f2).sqrt() / (c1 * c2).sqrt() * 0.5 * (ceff(f1) + ceff(f2))
}

/// Residual ZZ (Hz) = E11 - E10 - E01 + E00 of two coupled Duffing oscillators, by exact diagonalisation (5 levels each).
pub fn zz(f1: f64, a1: f64, f2: f64, a2: f64, j: f64) -> f64 {
    const N: usize = 5;
    let e = |n: usize, f: f64, a: f64| n as f64 * f + 0.5 * a * (n * n.saturating_sub(1)) as f64;
    let id = |i: usize, k: usize| i * N + k;
    let mut h = vec![vec![0.0; N * N]; N * N];
    for i in 0..N {
        for k in 0..N {
            h[id(i, k)][id(i, k)] = (e(i, f1, a1) + e(k, f2, a2)) / 1e9;
            for (di, dk) in [(1i32, 1i32), (1, -1), (-1, 1), (-1, -1)] {
                let (p, q) = (i as i32 + di, k as i32 + dk);
                if (0..N as i32).contains(&p) && (0..N as i32).contains(&q) {
                    let m = (i.max(p as usize) as f64).sqrt() * (k.max(q as usize) as f64).sqrt();
                    // -(a - a+)(b - b+): exchange terms +, pair terms -
                    let s = if di * dk < 0 { 1.0 } else { -1.0 };
                    h[id(i, k)][id(p as usize, q as usize)] = s * m * j / 1e9;
                }
            }
        }
    }
    let (ev, vec) = math::eigh(h);
    let find = |s: usize| (0..N * N).max_by(|&a, &b| vec[a][s].abs().total_cmp(&vec[b][s].abs())).map(|i| ev[i]).unwrap();
    (find(id(1, 1)) - find(id(1, 0)) - find(id(0, 1)) + find(id(0, 0))) * 1e9
}

pub fn bose(f: f64, t: f64) -> f64 {
    if t <= 0.0 { 0.0 } else { 1.0 / ((HBAR * 2.0 * PI * f / (KB * t)).exp() - 1.0) }
}
/// Two-level thermal population of |1>.
pub fn excited_population(f: f64, t: f64) -> f64 {
    1.0 / (1.0 + (HBAR * 2.0 * PI * f / (KB * t)).exp())
}

// ── relaxation channels, all as rates in 1/s ────────────────────────────────
pub fn rate_dielectric(f: f64, tan: f64, t: f64) -> f64 {
    2.0 * PI * f * tan * crate::line::tls_tanh(f, t)
}
/// Single-mode Purcell decay through a resonator of linewidth kappa (Hz).
pub fn rate_purcell(g: f64, fq: f64, fr: f64, kappa: f64) -> f64 {
    2.0 * PI * kappa * (g / (fr - fq)).powi(2) * (fq / fr)
}
/// Decay into a matched line through a capacitor.
pub fn rate_drive_line(cd: f64, csum: f64, f: f64, z0: f64) -> f64 {
    (2.0 * PI * f * cd).powi(2) * z0 / csum
}
/// Decay into the flux line of an asymmetric SQUID at its upper sweet spot (Koch et al. 2007, sec. IV B).
/// The line current noise 2 h_bar w / R acts through M on dH/dPhi = (pi/Phi0) d EJ sin(phi); ej and ec in Hz.
pub fn rate_flux_line(m: f64, ej: f64, ec: f64, d: f64, f: f64, r: f64) -> f64 {
    let el = PI / crate::PHI0 * d * ej * crate::H * (2.0 * ec / ej).powf(0.25);
    (el * m / HBAR).powi(2) * 2.0 * HBAR * 2.0 * PI * f / r
}
/// Mutual inductance between a long wire and a rectangular loop of height `s` starting at distance `r`, depth `depth`.
pub fn wire_loop_mutual(s: f64, r: f64, depth: f64) -> f64 {
    crate::MU0 * s / (2.0 * PI) * ((r + depth) / r).ln()
}
/// Dephasing from 1/f flux noise of amplitude `a` (flux quanta) where the slope is df01/dphi (Hz per flux quantum).
pub fn rate_flux_dephasing(slope: f64, a: f64) -> f64 {
    2.0 * PI * slope.abs() * a * 2f64.ln().sqrt()
}
/// Catelani et al.: single-junction transmon with quasiparticle density xqp and electrode gap (J).
pub fn rate_quasiparticle(f: f64, xqp: f64, gap: f64) -> f64 {
    xqp / PI * (2.0 * 2.0 * PI * f * gap / HBAR).sqrt()
}
/// Dephasing from residual photons in the readout mode (kappa, two_chi in Hz).
pub fn rate_photon_dephasing(kappa: f64, two_chi: f64, nbar: f64) -> f64 {
    2.0 * PI * kappa * two_chi * two_chi / (kappa * kappa + two_chi * two_chi) * nbar
}

#[derive(Debug, Clone, Serialize)]
pub struct Notch {
    pub f0: f64,
    pub ql: f64,
    pub qc: f64,
}
/// Feedline transmission past hanger resonators; returns complex S21.
pub fn s21(notches: &[Notch], f: f64) -> (f64, f64) {
    notches.iter().fold((1.0, 0.0), |a, n| {
        let y = 2.0 * n.ql * (f - n.f0) / n.f0;
        let k = n.ql / n.qc / (1.0 + y * y);
        let b = (1.0 - k, k * y);
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    })
}

// ── frequency collisions, Hertzberg et al. Table I ──────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Collision {
    pub kind: u8,
    pub qubits: Vec<usize>,
    /// Distance from the resonance condition, Hz.
    pub distance: f64,
    pub bound: f64,
}
pub const BOUNDS: [f64; 8] = [0.0, 17e6, 4e6, 30e6, 0.0, 17e6, 25e6, 17e6];

/// Every violated condition. `scale` widens or narrows the published bounds (1 = as published).
/// The higher-frequency qubit of each connected pair is taken as the control.
pub fn collisions(f: &[f64], a: &[f64], edges: &[(usize, usize)], scale: f64) -> Vec<Collision> {
    let mut out = vec![];
    each_condition(f, a, edges, |kind, qubits, d| {
        let bound = BOUNDS[kind as usize];
        if (kind == 4 && d > 0.0) || (kind != 4 && d.abs() < scale * bound) {
            out.push(Collision { kind, qubits: qubits.to_vec(), distance: d, bound });
        }
    });
    out
}
fn each_condition(f: &[f64], a: &[f64], edges: &[(usize, usize)], mut hit: impl FnMut(u8, &[usize], f64)) {
    let mut near: Vec<Vec<usize>> = vec![vec![]; f.len()];
    for &(p, q) in edges {
        let (j, k) = if f[p] >= f[q] { (p, q) } else { (q, p) };
        near[j].push(k);
        near[k].push(j);
        hit(1, &[j, k], f[j] - f[k]);
        hit(2, &[j, k], 2.0 * f[j] + a[j] - 2.0 * f[k]);
        hit(3, &[j, k], f[j] + a[j] - f[k]);
        // positive when the target lies below f12 of the control, i.e. outside the straddling regime
        hit(4, &[j, k], f[j] + a[j] - f[k]);
    }
    for j in 0..f.len() {
        for (x, &i) in near[j].iter().enumerate() {
            for &k in &near[j][x + 1..] {
                // only relevant when j is control of at least one of the two
                if f[j] < f[i] && f[j] < f[k] {
                    continue;
                }
                hit(5, &[j, i, k], f[i] - f[k]);
                hit(6, &[j, i, k], f[i] - f[k] - a[k]);
                hit(6, &[j, i, k], f[i] + a[i] - f[k]);
                hit(7, &[j, i, k], 2.0 * f[j] + a[j] - f[k] - f[i]);
            }
        }
    }
}
/// Smallest margin to any condition, in Hz beyond its bound; negative means a collision.
pub fn worst_margin(f: &[f64], a: &[f64], edges: &[(usize, usize)]) -> f64 {
    let mut m = f64::INFINITY;
    each_condition(f, a, edges, |k, _, d| m = m.min(if k == 4 { -d } else { d.abs() - BOUNDS[k as usize] }));
    m
}

/// Like `worst_margin`, but each distance is divided by how strongly independent frequency scatter moves it.
/// Maximising this brings a pattern closest to the best yield.
pub fn worst_scaled_margin(f: &[f64], a: &[f64], edges: &[(usize, usize)]) -> f64 {
    let mut m = f64::INFINITY;
    each_condition(f, a, edges, |k, _, d| {
        let spread = match k { 2 => 8f64, 7 => 6.0, _ => 2.0 }.sqrt();
        m = m.min(if k == 4 { -d } else { d.abs() - BOUNDS[k as usize] } / spread);
    });
    m
}

#[derive(Debug, Clone, Serialize)]
pub struct Yield {
    pub samples: usize,
    pub good: usize,
    pub fraction: f64,
    /// 95 % Wilson interval.
    pub low: f64,
    pub high: f64,
    pub sigma_f_hz: f64,
    pub seed: u64,
}
/// Fraction of chips without any collision when every qubit frequency scatters by `sigma_rel` (relative, one sigma).
pub fn collision_yield(f: &[f64], a: &[f64], edges: &[(usize, usize)], sigma_rel: f64, samples: usize, seed: u64) -> Yield {
    let mut rng = math::Rng(seed);
    let good = (0..samples).filter(|_| {
        let s: Vec<f64> = f.iter().map(|x| x * (1.0 + sigma_rel * rng.normal())).collect();
        worst_margin(&s, a, edges) >= 0.0
    }).count();
    let (n, p, z) = (samples as f64, good as f64 / samples as f64, 1.96);
    let (c, w) = (p + z * z / (2.0 * n), z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt());
    let d = 1.0 + z * z / n;
    Yield { samples, good, fraction: p, low: ((c - w) / d).max(0.0), high: ((c + w) / d).min(1.0), sigma_f_hz: sigma_rel * f.iter().sum::<f64>() / f.len().max(1) as f64, seed }
}

/// Lowest photon number at which the dispersive picture fails.
pub fn n_crit(g: f64, fq: f64, fr: f64) -> f64 {
    ((fr - fq) / (2.0 * g)).powi(2)
}
pub fn charging_energy_j(c: f64) -> f64 {
    E * E / (2.0 * c)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// SQuADDS measured devices: the Lamb shift g^2/D - g^2/S follows from g and the two frequencies.
    #[test]
    fn squadds_lamb_shift() {
        for (fq, fr, g, lamb) in [(4.216, 6.116, 60.0, 1.56), (4.451, 6.472, 70.0, 1.97), (4.101, 6.655, 52.0, 0.82)] {
            let l = g * g / ((fr - fq) * 1e3) - g * g / ((fr + fq) * 1e3);
            assert!((l / lamb - 1.0f64).abs() < 0.08, "{l} vs {lamb}");
        }
    }
    #[test]
    fn short_bus_is_a_capacitor_divider() {
        let (c, l) = (5e-15, 100e-6);
        let cl = l / (50.0 * 1.2e8);
        let j = bus_j(c, c, 50.0, 1.2e8, l, 90e-15, 90e-15, 5e9, 5e9);
        let lumped = 0.5 * 5e9 * (c * c / (2.0 * c + cl)) / 90e-15;
        assert!((j / lumped - 1.0).abs() < 0.02, "{j} vs {lumped}");
    }
    #[test]
    fn zz_matches_perturbation_theory() {
        let (f1, f2, a, j) = (5.1e9, 5.0e9, -300e6, 1.5e6);
        let d = f1 - f2;
        let pt = 2.0 * j * j * (1.0 / (d - a) - 1.0 / (d + a));
        let n = zz(f1, a, f2, a, j);
        assert!((n / pt - 1.0).abs() < 0.03, "{n} vs {pt}");
        assert!(zz(f1, a, f2, a, 0.0).abs() < 1e-3);
    }
    #[test]
    fn collision_table() {
        let a = [-330e6; 3];
        let e = [(0, 1), (1, 2)];
        // published example pattern, middle qubit is the control of both neighbours
        assert!(collisions(&[5.0e9, 5.14e9, 5.07e9], &a, &e, 1.0).is_empty());
        let kinds = |f: [f64; 3]| collisions(&f, &a, &e, 1.0).iter().map(|c| c.kind).collect::<Vec<_>>();
        assert!(kinds([5.13e9, 5.14e9, 5.07e9]).contains(&1));
        assert!(kinds([4.976e9, 5.14e9, 5.07e9]).contains(&2));
        assert!(kinds([4.80e9, 5.14e9, 5.07e9]).contains(&4));
        assert!(kinds([5.07e9, 5.14e9, 5.075e9]).contains(&5));
        assert!(kinds([4.90e9, 5.14e9, 5.05e9]).contains(&7));
    }
    #[test]
    fn yield_is_reproducible_and_falls_with_spread() {
        let (f, a, e) = ([5.0e9, 5.14e9, 5.07e9], [-330e6; 3], [(0, 1), (1, 2)]);
        let y = |s| collision_yield(&f, &a, &e, s, 4000, 7);
        assert_eq!(y(0.0).fraction, 1.0);
        assert_eq!(y(0.01).good, y(0.01).good);
        assert!(y(0.002).fraction > y(0.023).fraction);
    }
    #[test]
    fn thermal_population_at_20_mk() {
        // value quoted in the engineering plan: about 6.2e-6 at 5 GHz and 20 mK
        assert!((excited_population(5e9, 0.02) / 6.2e-6 - 1.0).abs() < 0.02);
    }
    #[test]
    fn notch_depth() {
        let n = [Notch { f0: 7e9, ql: 5000.0, qc: 5000.0 }];
        let (re, im) = s21(&n, 7e9);
        assert!(re.hypot(im) < 1e-12);
        let (re, im) = s21(&n, 6e9);
        assert!((re.hypot(im) - 1.0).abs() < 1e-3);
    }
}