//! Transmon: charge-basis diagonalisation, inverse design of the junction, SQUID tuning.
use crate::{math, E, H, HBAR, PHI0, PI};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Spectrum {
    pub f01: f64,
    pub f12: f64,
    pub alpha: f64,
    /// Peak-to-peak change of f01 with offset charge.
    pub charge_dispersion: f64,
    /// |<0|n|1>| Cooper-pair number matrix element.
    pub n01: f64,
}

pub fn ec_hz(c: f64) -> f64 {
    E * E / (2.0 * c) / H
}
pub fn ej_hz(ic: f64) -> f64 {
    ic * PHI0 / (2.0 * PI) / H
}
pub fn ic_from_ej(ej: f64) -> f64 {
    ej * H * 2.0 * PI / PHI0
}

/// Number of eigenvalues of the charge-basis matrix below x (Sturm sequence).
fn levels(ej: f64, ec: f64, ng: f64, ncut: i32, count: usize) -> Vec<f64> {
    let d: Vec<f64> = (-ncut..=ncut).map(|n| 4.0 * ec * (n as f64 - ng).powi(2)).collect();
    let b2 = (ej / 2.0).powi(2);
    let below = |x: f64| {
        let (mut c, mut q) = (0usize, 1.0f64);
        for (i, di) in d.iter().enumerate() {
            q = di - x - if i == 0 { 0.0 } else { b2 / q };
            if q == 0.0 {
                q = 1e-30 * ej.max(1.0);
            }
            c += (q < 0.0) as usize;
        }
        c
    };
    (0..count).map(|k| {
        let (mut lo, mut hi) = (-ej, 4.0 * ec * (ncut as f64 + 1.0).powi(2) + ej);
        for _ in 0..110 {
            let m = 0.5 * (lo + hi);
            if below(m) > k { hi = m } else { lo = m }
        }
        0.5 * (lo + hi)
    }).collect()
}

const NCUT: i32 = 20;

/// ej and ec in Hz.
pub fn f01(ej: f64, ec: f64) -> f64 {
    let l = levels(ej, ec, 0.25, NCUT, 2);
    l[1] - l[0]
}

/// Lowest `count` energies (Hz) and the magnitudes of the charge matrix elements between them, at offset charge 0.25.
pub fn ladder(ej: f64, ec: f64, count: usize) -> (Vec<f64>, Vec<Vec<f64>>) {
    let l = levels(ej, ec, 0.25, NCUT, count);
    let vec = |e: f64| {
        // inverse iteration on the tridiagonal matrix
        let n = (2 * NCUT + 1) as usize;
        let d: Vec<f64> = (-NCUT..=NCUT).map(|n| 4.0 * ec * (n as f64 - 0.25).powi(2) - e - 1e-9 * ej).collect();
        let o = -ej / 2.0;
        let mut x: Vec<f64> = (0..n).map(|i| 1.0 + 0.37 * (i as f64)).collect();
        for _ in 0..4 {
            let (mut c, mut y) = (vec![0.0; n], vec![0.0; n]);
            c[0] = o / d[0];
            y[0] = x[0] / d[0];
            for i in 1..n {
                let m = d[i] - o * c[i - 1];
                c[i] = o / m;
                y[i] = (x[i] - o * y[i - 1]) / m;
            }
            for i in (0..n - 1).rev() {
                y[i] -= c[i] * y[i + 1];
            }
            let s = y.iter().map(|v| v * v).sum::<f64>().sqrt();
            x = y.iter().map(|v| v / s).collect();
        }
        x
    };
    let v: Vec<Vec<f64>> = l.iter().map(|e| vec(*e)).collect();
    let n = v.iter().map(|p| v.iter().map(|q| p.iter().zip(q).enumerate().map(|(i, (a, b))| (i as f64 - NCUT as f64) * a * b).sum::<f64>().abs()).collect()).collect();
    (l, n)
}
pub fn spectrum(ej: f64, ec: f64) -> Spectrum {
    let (l, n) = ladder(ej, ec, 3);
    let (a, b) = (levels(ej, ec, 0.0, NCUT, 2), levels(ej, ec, 0.5, NCUT, 2));
    let (f01, f12) = (l[1] - l[0], l[2] - l[1]);
    Spectrum { f01, f12, alpha: f12 - f01, charge_dispersion: ((a[1] - a[0]) - (b[1] - b[0])).abs(), n01: n[0][1] }
}

/// Resonator shift 2 chi (Hz) between |0> and |1>, second order in the coupling, summed over six transmon levels with
/// their true matrix elements. `g` belongs to the 0-1 transition. The usual formula with ideal oscillator elements is
/// 20 to 30 % too small here, because its two main terms nearly cancel.
pub fn two_chi(ej: f64, ec: f64, g: f64, fr: f64) -> f64 {
    let (e, n) = ladder(ej, ec, 6);
    let pull = |j: usize| (0..6).filter(|k| *k != j).map(|k| {
        let w = e[k] - e[j];
        (g * n[j][k] / n[0][1]).powi(2) * 2.0 * w / (w * w - fr * fr)
    }).sum::<f64>();
    pull(0) - pull(1)
}
/// Josephson energy (Hz) that gives the wanted f01 for a charging energy ec (Hz).
pub fn ej_for_f01(target: f64, ec: f64) -> Option<f64> {
    let guess = (target + ec).powi(2) / (8.0 * ec);
    math::bisect(guess * 0.3, guess * 3.0, |ej| f01(ej, ec) - target)
}

/// Effective EJ of a SQUID with asymmetry d at flux phi (in flux quanta).
pub fn squid_ej(ej_sum: f64, d: f64, phi: f64) -> f64 {
    let (c, s) = ((PI * phi).cos(), (PI * phi).sin());
    ej_sum * (c * c + d * d * s * s).sqrt()
}

/// Junction inductance at zero phase.
pub fn lj(ic: f64) -> f64 {
    PHI0 / (2.0 * PI * ic)
}
/// Room-temperature junction resistance from the Ambegaokar-Baratoff relation at low temperature.
pub fn rn(ic: f64, gap_j: f64) -> f64 {
    PI * gap_j / (2.0 * E * ic)
}
/// Zero-point check used by the pulse model.
pub fn drive_rate(cd: f64, csum: f64, f: f64, volts: f64) -> f64 {
    // Omega = (Cd/Csum) V Q_zpf / hbar with Q_zpf = sqrt(hbar w Csum / 2)
    cd / csum * volts * (HBAR * 2.0 * PI * f * csum / 2.0).sqrt() / HBAR
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_limits() {
        // brief's demo: C = 80 fF, Ic = 29 nA, about 5 GHz by the asymptotic formula
        let (ec, ej) = (ec_hz(80e-15), ej_hz(29e-9));
        let s = spectrum(ej, ec);
        let asym = (8.0 * ej * ec).sqrt() - ec;
        assert!((s.f01 / asym - 1.0).abs() < 0.01, "{} vs {asym}", s.f01);
        assert!(s.alpha < -ec && s.alpha > -1.3 * ec);
        // n01 = (EJ/8EC)^(1/4)/sqrt2 to leading order
        assert!((s.n01 / ((ej / (8.0 * ec)).powf(0.25) / 2f64.sqrt()) - 1.0).abs() < 0.05, "{}", s.n01);
        assert!(s.charge_dispersion < 1e5);
        let e = ej_for_f01(5e9, ec).unwrap();
        assert!((f01(e, ec) - 5e9).abs() < 1.0);
    }
    /// Exact diagonalisation of the qubit and resonator with QuTiP gives -1.7933 MHz here (verification/referee.py).
    #[test]
    fn readout_shift() {
        let x = two_chi(1.459673e10, 2.284486e8, 9.764910e7, 6.7e9);
        assert!((x / -1.7933e6 - 1.0).abs() < 0.05, "{x}");
    }
    #[test]
    fn squid_is_periodic_and_symmetric() {
        assert!((squid_ej(1.0, 0.0, 0.5)).abs() < 1e-12);
        assert!((squid_ej(1.0, 0.3, 0.5) - 0.3).abs() < 1e-12);
        assert!((squid_ej(2.0, 0.1, 1.0) - 2.0).abs() < 1e-12);
    }
}
