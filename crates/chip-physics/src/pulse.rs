//! Driven transmon with relaxation and dephasing: Lindblad master equation, four levels, rotating frame, RK4.
use crate::PI;
use serde::{Deserialize, Serialize};

const N: usize = 4;
type C = (f64, f64);
type M = [[C; N]; N];

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pulse {
    /// Total duration, seconds.
    pub duration: f64,
    /// Rotation angle in radians aimed for on the 0-1 transition.
    pub angle: f64,
    /// Derivative correction on the other quadrature (DRAG). 0 switches it off, 1 is the standard first-order value.
    pub drag: f64,
    /// Drive frequency minus f01, Hz.
    pub detuning: f64,
    /// Square envelope instead of a raised Gaussian.
    pub square: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Trace {
    pub t: Vec<f64>,
    /// Populations of levels 0 to 3 at each time.
    pub p: Vec<[f64; N]>,
    pub leakage: f64,
    pub trace_error: f64,
    pub peak_rabi: f64,
}

fn mm(a: &M, b: &M) -> M {
    let mut r = [[(0.0, 0.0); N]; N];
    for i in 0..N {
        for k in 0..N {
            let x = a[i][k];
            if x == (0.0, 0.0) {
                continue;
            }
            for j in 0..N {
                let y = b[k][j];
                r[i][j].0 += x.0 * y.0 - x.1 * y.1;
                r[i][j].1 += x.0 * y.1 + x.1 * y.0;
            }
        }
    }
    r
}

/// alpha in Hz (negative), t1 and t2 in seconds, p1 = initial thermal population of level 1, nth = bath occupation.
pub fn evolve(alpha: f64, t1: f64, t2: f64, p1: f64, nth: f64, pulse: Pulse, points: usize) -> Trace {
    let sigma = pulse.duration / 4.0;
    let edge = (-0.5 * (pulse.duration / 2.0 / sigma).powi(2)).exp();
    let raw = |t: f64| {
        let g = (-0.5 * ((t - pulse.duration / 2.0) / sigma).powi(2)).exp();
        if pulse.square { (1.0, 0.0) } else { ((g - edge) / (1.0 - edge), -(t - pulse.duration / 2.0) / (sigma * sigma) * g / (1.0 - edge)) }
    };
    let ns = 2000;
    let area: f64 = (0..ns).map(|i| raw((i as f64 + 0.5) / ns as f64 * pulse.duration).0).sum::<f64>() * pulse.duration / ns as f64;
    let amp = pulse.angle / area;
    let (al, det) = (2.0 * PI * alpha, 2.0 * PI * pulse.detuning);
    let gphi = (1.0 / t2 - 0.5 / t1).max(0.0);
    let (down, up) = ((nth + 1.0) / t1 / (1.0 + 2.0 * nth), nth / t1 / (1.0 + 2.0 * nth));
    let rhs = |t: f64, r: &M| -> M {
        let (e, de) = raw(t);
        let (ox, oy) = (amp * e, -pulse.drag * amp * de / al);
        let mut h = [[(0.0, 0.0); N]; N];
        for n in 0..N {
            h[n][n].0 = -(n as f64) * det + 0.5 * al * (n * n.saturating_sub(1)) as f64;
            if n + 1 < N {
                let s = ((n + 1) as f64).sqrt() / 2.0;
                // (ox - i oy)/2 a+ + h.c.: row n+1, column n carries the raising element
                h[n + 1][n] = (ox * s, oy * s);
                h[n][n + 1] = (ox * s, -oy * s);
            }
        }
        let (a, b) = (mm(&h, r), mm(r, &h));
        let mut d = [[(0.0, 0.0); N]; N];
        for i in 0..N {
            for j in 0..N {
                let (x, y) = (a[i][j].0 - b[i][j].0, a[i][j].1 - b[i][j].1);
                d[i][j] = (y, -x);
                let (fi, fj) = (i as f64, j as f64);
                let top = |n: usize| if n + 1 < N { n as f64 + 1.0 } else { 0.0 };
                let loss = 0.5 * down * (fi + fj) + 0.5 * up * (top(i) + top(j)) + gphi * (fi - fj).powi(2);
                d[i][j].0 -= loss * r[i][j].0;
                d[i][j].1 -= loss * r[i][j].1;
                if i + 1 < N && j + 1 < N {
                    let g = down * ((fi + 1.0) * (fj + 1.0)).sqrt();
                    d[i][j].0 += g * r[i + 1][j + 1].0;
                    d[i][j].1 += g * r[i + 1][j + 1].1;
                }
                if i > 0 && j > 0 {
                    let g = up * (fi * fj).sqrt();
                    d[i][j].0 += g * r[i - 1][j - 1].0;
                    d[i][j].1 += g * r[i - 1][j - 1].1;
                }
            }
        }
        d
    };
    // step resolves the fastest rotation in the frame
    let wmax = 3.0 * al.abs() * 2.0 + 3.0 * det.abs() + 3.0 * amp.abs();
    let per = ((pulse.duration / points as f64) * wmax / 0.05).ceil().max(1.0) as usize;
    let dt = pulse.duration / (points * per) as f64;
    let mut r = [[(0.0, 0.0); N]; N];
    r[0][0].0 = 1.0 - p1;
    r[1][1].0 = p1;
    let pop = |r: &M| [r[0][0].0, r[1][1].0, r[2][2].0, r[3][3].0];
    let (mut ts, mut ps) = (vec![0.0], vec![pop(&r)]);
    let axpy = |r: &M, k: &M, s: f64| { let mut o = *r; for i in 0..N { for j in 0..N { o[i][j].0 += s * k[i][j].0; o[i][j].1 += s * k[i][j].1; } } o };
    for step in 0..points * per {
        let t = step as f64 * dt;
        let k1 = rhs(t, &r);
        let k2 = rhs(t + dt / 2.0, &axpy(&r, &k1, dt / 2.0));
        let k3 = rhs(t + dt / 2.0, &axpy(&r, &k2, dt / 2.0));
        let k4 = rhs(t + dt, &axpy(&r, &k3, dt));
        for (k, w) in [(&k1, 1.0), (&k2, 2.0), (&k3, 2.0), (&k4, 1.0)] {
            r = axpy(&r, k, dt * w / 6.0);
        }
        if (step + 1) % per == 0 {
            ts.push(t + dt);
            ps.push(pop(&r));
        }
    }
    let last = *ps.last().unwrap();
    Trace { t: ts, leakage: last[2] + last[3], trace_error: (last.iter().sum::<f64>() - 1.0).abs(), p: ps, peak_rabi: amp / (2.0 * PI) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LONG: f64 = 1e3;
    #[test]
    fn rabi_matches_the_analytic_two_level_result() {
        // large anharmonicity isolates two levels
        let p = Pulse { duration: 200e-9, angle: 6.0 * PI, drag: 0.0, detuning: 0.0, square: true };
        let tr = evolve(-5e9, LONG, LONG, 0.0, 0.0, p, 60);
        for (t, q) in tr.t.iter().zip(&tr.p) {
            let exact = (6.0 * PI * t / 200e-9 / 2.0).sin().powi(2);
            assert!((q[1] - exact).abs() < 1e-3, "{t}: {} vs {exact}", q[1]);
        }
    }
    #[test]
    fn decay_matches_exponential() {
        let p = Pulse { duration: 50e-6, angle: 0.0, drag: 0.0, detuning: 0.0, square: true };
        let tr = evolve(-1e6, 30e-6, 40e-6, 1.0, 0.0, p, 50);
        for (t, q) in tr.t.iter().zip(&tr.p) {
            assert!((q[1] - (-t / 30e-6).exp()).abs() < 1e-3);
        }
        assert!(tr.trace_error < 1e-9);
    }
    #[test]
    fn drag_reduces_leakage() {
        let mk = |drag| evolve(-250e6, LONG, LONG, 0.0, 0.0, Pulse { duration: 12e-9, angle: PI, drag, detuning: 0.0, square: false }, 20).leakage;
        assert!(mk(1.0) < 0.3 * mk(0.0), "{} vs {}", mk(1.0), mk(0.0));
    }
}
