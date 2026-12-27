//! Coplanar waveguide: impedance, velocity, kinetic inductance, conductor loss, quarter-wave resonators, coupled lines.
use crate::{field, math, EPS0, H, HBAR, KB, MU0, PI};
use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub struct Film {
    pub thickness_m: f64,
    pub tc: f64,
    pub lambda0_m: f64,
}
impl Film {
    /// Energy gap (J), BCS weak coupling with the usual tanh interpolation in temperature.
    pub fn gap(&self, t: f64) -> f64 {
        if t >= self.tc {
            return 0.0;
        }
        1.764 * KB * self.tc * (1.74 * (self.tc / t.max(1e-6) - 1.0).sqrt()).tanh()
    }
    /// Penetration depth, two-fluid model.
    pub fn lambda(&self, t: f64) -> f64 {
        self.lambda0_m / (1.0 - (t / self.tc).min(0.9999).powi(4)).sqrt()
    }
    /// sigma1/sigma2 at frequency f, thermal Mattis-Bardeen in the limit kT, hf << gap.
    pub fn loss_ratio(&self, f: f64, t: f64) -> f64 {
        let d = self.gap(t);
        let x = H * f / (2.0 * KB * t);
        let b = (-d / (KB * t)).exp();
        // sinh(x) K0(x) = (1 - exp(-2x))/2 * [exp(x) K0(x)]
        let s1 = 4.0 * d / (H * f) * b * 0.5 * (1.0 - (-2.0 * x).exp()) * math::bessel_k0_scaled(x);
        // this form stays valid up to the critical temperature
        let s2 = PI * d / (H * f) * (d / (2.0 * KB * t)).tanh();
        s1 / s2
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub c: f64,
    pub l: f64,
    pub z0: f64,
    pub v: f64,
    pub eps_eff: f64,
    /// Kinetic share of the total inductance.
    pub alpha_k: f64,
}

/// w and g in metres. Formulas: Göppl et al. eqs 2 to 5; kinetic term: surface reactance with the Collins/Gao CPW geometry factors.
pub fn cpw(w: f64, g: f64, er: f64, film: Film, t: f64) -> Line { cpw_covered(w, g, er, None, film, t) }
/// The same line with a grounded chip at the height `cover` (m) above it. The upper half-space becomes a strip of that height,
/// which conformal mapping turns into another elliptic modulus (Simons, Coplanar Waveguide Circuits, 2001, section 2.2.3). The
/// kinetic term keeps the current distribution of the open line.
pub fn cpw_covered(w: f64, g: f64, er: f64, cover: Option<f64>, film: Film, t: f64) -> Line {
    let k = w / (w + 2.0 * g);
    let (kk, kp) = (math::ellip_k(k), math::ellip_k((1.0 - k * k).sqrt()));
    let below = kk / kp;
    let above = cover.map_or(below, |h| {
        // tanh(a) / tanh(b); the complementary modulus is computed without cancellation
        let (a, b) = (PI * w / (4.0 * h), PI * (w + 2.0 * g) / (4.0 * h));
        let k3 = a.tanh() / b.tanh();
        let k3p = ((b - a).sinh() * (b + a).sinh()).sqrt() / (b.sinh() * a.cosh());
        // K(k) for k near 1 from its complement
        let big = |k: f64, kc: f64| if kc < 1e-6 { (4.0 / kc.max(1e-300)).ln() } else { math::ellip_k(k) };
        big(k3, k3p) / big(k3p, k3)
    });
    let eps_eff = (above + er * below) / (above + below);
    let c = 2.0 * EPS0 * (above + er * below);
    let lm = MU0 / (2.0 * (above + below));
    let d = film.thickness_m;
    let s = w + 2.0 * g;
    // current crowding on centre strip and ground edges
    let lr = ((1.0 + k) / (1.0 - k)).ln();
    let pre = 1.0 / (4.0 * w * (1.0 - k * k) * kk * kk);
    let geo = pre * (PI + (4.0 * PI * w / d).ln() - k * lr) + k * pre * (PI + (4.0 * PI * s / d).ln() - lr / k);
    let lam = film.lambda(t);
    let lk = MU0 * lam * (1.0 / (d / lam).tanh()) * geo;
    let l = lm + lk.max(0.0);
    Line { c, l, z0: (l / c).sqrt(), v: 1.0 / (l * c).sqrt(), eps_eff, alpha_k: lk.max(0.0) / l }
}

/// Length of a quarter-wave line, shorted at one end and loaded by `cl` at the open end, resonant at `f`.
pub fn quarter_wave_length(line: &Line, f: f64, cl: f64) -> f64 {
    let w = 2.0 * PI * f;
    (1.0 / (w * line.z0 * cl)).atan() * line.v / w
}
/// Resonance of the same structure for a given length.
pub fn quarter_wave_frequency(line: &Line, len: f64, cl: f64) -> f64 {
    let f0 = line.v / (4.0 * len);
    math::bisect(f0 * 1e-3, f0, |f| quarter_wave_length(line, f, cl) - len).unwrap_or(f0)
}
/// Equivalent lumped capacitance seen at the open end: half the slope of the input susceptance.
pub fn quarter_wave_cap(line: &Line, len: f64, cl: f64, f: f64) -> f64 {
    let th = 2.0 * PI * f * len / line.v;
    0.5 * (cl + len / (line.z0 * line.v) / th.sin().powi(2))
}

/// Voltage coupling coefficient C12/sqrt(C11 C22) of two parallel CPWs with a ground strip `web` between them.
/// Under a facing chip the electric and magnetic coefficients differ; the coupler sits at the shorted end of a resonator, where the
/// current is largest, so the magnetic one is returned (that of the same strips without dielectric).
pub fn cpw_pair_coupling(w: f64, g: f64, web: f64, er: f64, cover: Option<f64>) -> f64 {
    let far = 60.0 * (w + 2.0 * g);
    let s = w + 2.0 * g + web;
    let e = w / 2.0;
    let strips = [(-far, -e - g, 0), (-e, e, 1), (e + g, e + g + web, 0), (s - e, s + e, 2), (s + e + g, s + far, 0)];
    let c = field::strips_2d(&strips, if cover.is_some() { 1.0 } else { er }, cover, 50);
    -c[0][1] / (c[0][0] * c[1][1]).sqrt()
}

/// Coupling quality factor of a quarter-wave resonator whose section of electrical length theta runs beside a matched
/// feedline with coupling coefficient k: Qc = pi / (2 k^2 sin^2 theta). Derived in docs/PHYSICS.md.
pub fn feedline_qc(k: f64, coupler_len: f64, f: f64, v: f64) -> f64 {
    PI / (2.0 * (k * (2.0 * PI * f * coupler_len / v).sin()).powi(2))
}

/// Conductor quality factor from thermal quasiparticles.
pub fn conductor_q(line: &Line, film: Film, f: f64, t: f64) -> f64 {
    1.0 / (line.alpha_k * film.loss_ratio(f, t)).max(1e-30)
}

/// Saturation of two-level-system loss with temperature.
pub fn tls_tanh(f: f64, t: f64) -> f64 {
    (HBAR * 2.0 * PI * f / (2.0 * KB * t)).tanh()
}

#[cfg(test)]
mod tests {
    use super::*;
    const AL: Film = Film { thickness_m: 200e-9, tc: 1.23, lambda0_m: 43e-9 };
    /// Göppl et al.: w 10 um, gap 6.6 um. Their fitted eps_eff is 5.05; use the matching er so the comparison is about
    /// geometry. Measured resonators: Table I (half-wave), 14.220 mm at 4.6846 GHz.
    #[test]
    fn goeppl_resonators() {
        let l = cpw(10e-6, 6.6e-6, 2.0 * 5.05 - 1.0, AL, 0.02);
        assert!((l.z0 - 59.7).abs() < 1.5, "Z0 {}", l.z0);
        assert!(l.alpha_k > 0.002 && l.alpha_k < 0.03, "kinetic share {}", l.alpha_k);
        for (len, f) in [(28.449e-3, 2.3430e9), (18.970e-3, 3.5199e9), (14.220e-3, 4.6846e9), (9.48e-3, 7.0162e9)] {
            let calc = l.v / (2.0 * len);
            assert!((calc / f - 1.0).abs() < 0.015, "{len}: {calc:e} vs {f:e}");
        }
    }
    /// Tutorial example: er 11.9, 10/5.806 um line has 49.568 ohm; 4.42 mm quarter wave simulates at 6.81 GHz.
    #[test]
    fn tutorial_line() {
        let l = cpw(10e-6, 5.806e-6, 11.9, Film { lambda0_m: 1e-12, ..AL }, 0.02);
        assert!((l.z0 - 49.568).abs() < 0.1, "Z0 {}", l.z0);
        let f = quarter_wave_frequency(&l, 4.42e-3, 0.0);
        assert!((f / 6.81e9 - 1.0).abs() < 0.03, "{f:e}");
    }
    /// Line under a facing ground plane against the numerical strip solution, and the published trend: 1 um of chip spacing near
    /// 8 um moves a resonator by about 2 %, upwards when the chips come closer (Kosen et al. 2022, supplement 5.2).
    #[test]
    fn covered_line() {
        let ideal = Film { lambda0_m: 1e-12, ..AL };
        for h in [3.0, 8.0, 20.0, 100.0] {
            let l = cpw_covered(10e-6, 6e-6, 11.9, Some(h * 1e-6), ideal, 0.02);
            let s = [(-500.0, -11.0, 0), (-5.0, 5.0, 1), (11.0, 500.0, 0)];
            let (c, air) = (field::strips_2d(&s, 11.9, Some(h), 160)[0][0], field::strips_2d(&s, 1.0, Some(h), 160)[0][0]);
            assert!((l.c / c - 1.0).abs() < 0.03, "h {h}: C {:e} vs {c:e}", l.c);
            let v = 1.0 / (c * MU0 * EPS0 / air).sqrt();
            assert!((l.v / v - 1.0).abs() < 0.03, "h {h}: v {:e} vs {v:e}", l.v);
        }
        let open = cpw(10e-6, 6e-6, 11.9, ideal, 0.02);
        let far = cpw_covered(10e-6, 6e-6, 11.9, Some(5e-3), ideal, 0.02);
        assert!((far.v / open.v - 1.0).abs() < 1e-3 && (far.z0 / open.z0 - 1.0).abs() < 1e-3);
        let v = |h: f64| cpw_covered(10e-6, 6e-6, 11.9, Some(h * 1e-6), AL, 0.02).v;
        let shift = v(7.0) / v(8.0) - 1.0;
        assert!((0.005..0.03).contains(&shift), "{shift}");
    }
    #[test]
    fn loaded_resonator_inverts() {
        let l = cpw(10e-6, 6e-6, 11.9, AL, 0.02);
        let len = quarter_wave_length(&l, 7e9, 20e-15);
        assert!((quarter_wave_frequency(&l, len, 20e-15) / 7e9 - 1.0).abs() < 1e-9);
        assert!(len < l.v / 28e9);
        // unloaded limit: C = pi / (4 w Z0)
        let c = quarter_wave_cap(&l, l.v / 28e9, 0.0, 7e9);
        assert!((c / (PI / (4.0 * 2.0 * PI * 7e9 * l.z0)) - 1.0).abs() < 1e-9);
    }
    /// The closed-form Qc against a direct solution of the coupled-line equations. Even and odd modes of a homogeneous
    /// pair travel at the same speed; terminate, sweep, and read the 3 dB width of the notch.
    #[test]
    fn coupling_q_matches_coupled_line_network() {
        type C = (f64, f64);
        let mul = |a: C, b: C| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let div = |a: C, b: C| { let d = b.0 * b.0 + b.1 * b.1; ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d) };
        let (z0, v, k, lc, ltot) = (50.0, 1.18e8, 0.05, 400e-6, 4.2e-3);
        // V' = -jw L I, I' = -jw C V with L = (Z0/v)[[1,k],[k,1]]/sqrt(1-k^2), C = (1/(Z0 v))[[1,-k],[-k,1]]/sqrt(1-k^2)
        let s21 = |f: f64| -> f64 {
            let th = 2.0 * PI * f * lc / v;
            let (ze, zo) = (z0 * ((1.0 + k) / (1.0 - k) as f64).sqrt(), z0 * ((1.0 - k) / (1.0 + k) as f64).sqrt());
            // impedance matrix blocks for even/odd lines: Zself = -j Z cot, Zthru = -j Z csc
            let (s, t) = ((ze + zo) / 2.0, (ze - zo) / 2.0);
            let (cot, csc) = (1.0 / th.tan(), 1.0 / th.sin());
            // ports: 1 feed in, 2 feed out, 3 resonator at shorted end, 4 resonator towards open end
            let z = |a: f64| (0.0, -a);
            let zm = [[z(s * cot), z(s * csc), z(t * cot), z(t * csc)], [z(s * csc), z(s * cot), z(t * csc), z(t * cot)],
                      [z(t * cot), z(t * csc), z(s * cot), z(s * csc)], [z(t * csc), z(t * cot), z(s * csc), z(s * cot)]];
            let zl4 = (0.0, -z0 / (2.0 * PI * f * (ltot - lc) / v).tan()); // open stub
            // (Z + Zterm) I = V, port 1 driven by 2 V behind z0
            let term = [(z0, 0.0), (z0, 0.0), (0.0, 0.0), zl4];
            let mut m = zm;
            for i in 0..4 { m[i][i] = (m[i][i].0 + term[i].0, m[i][i].1 + term[i].1); }
            let mut b = [(2.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)];
            for i in 0..4 {
                for r in i + 1..4 {
                    let q = div(m[r][i], m[i][i]);
                    for c in i..4 { let x = mul(q, m[i][c]); m[r][c] = (m[r][c].0 - x.0, m[r][c].1 - x.1); }
                    let x = mul(q, b[i]); b[r] = (b[r].0 - x.0, b[r].1 - x.1);
                }
            }
            for i in (0..4).rev() {
                let mut a = b[i];
                for c in i + 1..4 { let x = mul(m[i][c], b[c]); a = (a.0 - x.0, a.1 - x.1); }
                b[i] = div(a, m[i][i]);
            }
            z0 * b[1].0.hypot(b[1].1) // V2 = -I2 z0; incident wave is 1 V
        };
        let f0 = v / (4.0 * ltot);
        let (mut best, mut fb) = (9.9, f0);
        for i in 0..40001 { let f = f0 * (0.99 + 0.02 * i as f64 / 40000.0); let s = s21(f); if s < best { best = s; fb = f; } }
        let target = 0.5f64.sqrt();
        let hi = math::bisect(fb, fb * 1.01, |f| s21(f) - target).unwrap();
        let lo = math::bisect(fb * 0.99, fb, |f| s21(f) - target).unwrap();
        let q = fb / (hi - lo);
        let formula = feedline_qc(k, lc, fb, v);
        assert!(best < 0.05, "a lossless notch reaches zero, got {best}");
        assert!((q / formula - 1.0).abs() < 0.03, "network {q}, formula {formula}");
    }
    #[test]
    fn quasiparticle_loss_vanishes_when_cold() {
        assert!(AL.loss_ratio(5e9, 0.02) < 1e-20);
        assert!(AL.loss_ratio(5e9, 0.3) > 1e-4);
        assert!((AL.gap(0.02) / crate::E * 1e6 - 187.0).abs() < 2.0);
    }
}
