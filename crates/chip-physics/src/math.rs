//! Small numerical kernels: elliptic integral, dense solve, GMRES, symmetric eigenproblems, Bessel, random numbers.
use rayon::prelude::*;

/// Complete elliptic integral of the first kind, argument is the modulus k.
pub fn ellip_k(k: f64) -> f64 {
    let (mut a, mut g) = (1.0, (1.0 - k * k).sqrt());
    while (a - g).abs() > 1e-15 * a {
        let m = 0.5 * (a + g);
        g = (a * g).sqrt();
        a = m;
    }
    std::f64::consts::PI / (2.0 * a)
}

/// Solve A x = b for several right-hand sides with partial pivoting. `a` is row-major n by n.
pub fn solve_dense(mut a: Vec<f64>, n: usize, mut b: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    for i in 0..n {
        let p = (i..n).max_by(|&x, &y| a[x * n + i].abs().total_cmp(&a[y * n + i].abs()))?;
        if a[p * n + i].abs() < 1e-300 {
            return None;
        }
        if p != i {
            for j in 0..n {
                a.swap(i * n + j, p * n + j);
            }
            b.iter_mut().for_each(|v| v.swap(i, p));
        }
        let (top, rest) = a.split_at_mut((i + 1) * n);
        let row = &top[i * n..];
        for (r, chunk) in rest.chunks_mut(n).enumerate() {
            let f = chunk[i] / row[i];
            if f != 0.0 {
                for j in i..n {
                    chunk[j] -= f * row[j];
                }
                b.iter_mut().for_each(|v| v[i + 1 + r] -= f * v[i]);
            }
        }
    }
    for v in b.iter_mut() {
        for i in (0..n).rev() {
            let s: f64 = (i + 1..n).map(|j| a[i * n + j] * v[j]).sum();
            v[i] = (v[i] - s) / a[i * n + i];
        }
    }
    Some(b)
}

/// Conjugate gradients for a dense symmetric positive matrix with unit diagonal, several right-hand sides in lockstep so
/// that each pass over the matrix serves all of them. Returns solutions and the largest true relative residual.
pub fn cg_multi(a: &[f32], n: usize, b: &[Vec<f64>], tol: f64, max_it: usize) -> (Vec<Vec<f64>>, f64) {
    let m = b.len();
    let mul = |p: &[Vec<f64>]| -> Vec<Vec<f64>> {
        // interleave the vectors: all products for one matrix row stay in cache
        let mut x = vec![0f32; n * m];
        p.iter().enumerate().for_each(|(k, v)| v.iter().enumerate().for_each(|(i, q)| x[i * m + k] = *q as f32));
        let rows: Vec<f64> = a.par_chunks(n).flat_map_iter(|r| {
            let mut s = vec![0f64; m];
            for (block, xb) in r.chunks(256).zip(x.chunks(256 * m)) {
                let mut t = vec![0f32; m];
                for (v, y) in block.iter().zip(xb.chunks_exact(m)) {
                    t.iter_mut().zip(y).for_each(|(p, q)| *p += v * q);
                }
                s.iter_mut().zip(&t).for_each(|(p, q)| *p += *q as f64);
            }
            s
        }).collect();
        (0..m).map(|k| rows.iter().skip(k).step_by(m).copied().collect()).collect()
    };
    let dot = |x: &[f64], y: &[f64]| -> f64 { x.iter().zip(y).map(|(p, q)| p * q).sum() };
    let norm: Vec<f64> = b.iter().map(|v| dot(v, v).sqrt().max(1e-300)).collect();
    let (mut x, mut r, mut p) = (vec![vec![0.0; n]; m], b.to_vec(), b.to_vec());
    let mut rr: Vec<f64> = r.iter().map(|v| dot(v, v)).collect();
    for _ in 0..max_it {
        if (0..m).all(|k| rr[k].sqrt() < tol * norm[k]) {
            break;
        }
        let ap = mul(&p);
        for k in 0..m {
            if rr[k].sqrt() < 0.1 * tol * norm[k] {
                p[k].iter_mut().for_each(|v| *v = 0.0);
                continue;
            }
            let al = rr[k] / dot(&p[k], &ap[k]);
            for i in 0..n {
                x[k][i] += al * p[k][i];
                r[k][i] -= al * ap[k][i];
            }
            let new = dot(&r[k], &r[k]);
            let be = new / rr[k];
            rr[k] = new;
            for i in 0..n {
                p[k][i] = r[k][i] + be * p[k][i];
            }
        }
    }
    let ax = mul(&x);
    let res = (0..m).map(|k| ax[k].iter().zip(&b[k]).map(|(p, q)| (p - q) * (p - q)).sum::<f64>().sqrt() / norm[k]).fold(0.0, f64::max);
    (x, res)
}
/// Eigenvalues (ascending) and eigenvectors (rows) of a real symmetric matrix by cyclic Jacobi rotations.
pub fn eigh(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for i in 0..n {
        v[i][i] = 1.0;
    }
    let scale: f64 = a.iter().flatten().map(|x| x * x).sum::<f64>().max(1e-300);
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off < 1e-28 * scale {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let t = {
                    let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                    let s = if th >= 0.0 { 1.0 } else { -1.0 };
                    s / (th.abs() + (th * th + 1.0).sqrt())
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (x, y) = (a[k][p], a[k][q]);
                    a[k][p] = c * x - s * y;
                    a[k][q] = s * x + c * y;
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[q][k]);
                    a[p][k] = c * x - s * y;
                    a[q][k] = s * x + c * y;
                    let (x, y) = (v[p][k], v[q][k]);
                    v[p][k] = c * x - s * y;
                    v[q][k] = s * x + c * y;
                }
            }
        }
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    (idx.iter().map(|&i| a[i][i]).collect(), idx.iter().map(|&i| v[i].clone()).collect())
}

/// Modified Bessel functions I0 and K0 for x > 0 (series below 2, asymptotic fits above; about 1e-7 relative).
pub fn bessel_i0(x: f64) -> f64 {
    let (mut s, mut t) = (1.0, 1.0);
    if x < 30.0 {
        for k in 1..200 {
            t *= (x / 2.0 / k as f64).powi(2);
            s += t;
            if t < 1e-17 * s {
                break;
            }
        }
        s
    } else {
        x.exp() / (2.0 * std::f64::consts::PI * x).sqrt() * (1.0 + 1.0 / (8.0 * x) + 9.0 / (128.0 * x * x))
    }
}
/// K0 scaled by exp(x), from the integral K0(x) = int_0^inf exp(-x cosh t) dt.
pub fn bessel_k0_scaled(x: f64) -> f64 {
    let tmax = (1.0 + 40.0 / x).acosh();
    let n = 400;
    let h = tmax / n as f64;
    let f = |t: f64| (-x * (t.cosh() - 1.0)).exp();
    (0..=n).map(|i| f(i as f64 * h) * if i == 0 || i == n { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 }).sum::<f64>() * h / 3.0
}

/// Deterministic generator (splitmix64) so every Monte Carlo result can be replayed from its seed.
pub struct Rng(pub u64);
impl Rng {
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.uniform()).ln()).sqrt() * (2.0 * std::f64::consts::PI * self.uniform()).cos()
    }
}

/// Root of a monotonic function by bisection on [lo, hi].
pub fn bisect(mut lo: f64, mut hi: f64, f: impl Fn(f64) -> f64) -> Option<f64> {
    let s = f(lo).signum();
    if s == f(hi).signum() {
        return None;
    }
    for _ in 0..200 {
        let m = 0.5 * (lo + hi);
        if m == lo || m == hi {
            break;
        }
        if f(m).signum() == s { lo = m } else { hi = m }
    }
    Some(0.5 * (lo + hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kernels_match_reference_values() {
        assert!((ellip_k(0.0) - std::f64::consts::FRAC_PI_2).abs() < 1e-14);
        assert!((ellip_k(0.5) - 1.685_750_354_812_596).abs() < 1e-12);
        assert!((bessel_i0(1.0) - 1.266_065_877_752_008).abs() < 1e-12);
        assert!((bessel_k0_scaled(1.0) * (-1f64).exp() - 0.421_024_438_240_708).abs() < 1e-8);
        let (e, v) = eigh(vec![vec![2.0, 1.0], vec![1.0, 2.0]]);
        assert!((e[0] - 1.0).abs() < 1e-12 && (e[1] - 3.0).abs() < 1e-12 && (v[1][0].abs() - 0.5f64.sqrt()).abs() < 1e-12);
        let a = vec![1.0, 0.3, 0.0, 0.3, 1.0, 0.2, 0.0, 0.2, 1.0];
        let b = vec![1.0, 2.0, 3.0];
        let x = &solve_dense(a.clone(), 3, vec![b.clone()]).unwrap()[0];
        let f: Vec<f32> = a.iter().map(|v| *v as f32).collect();
        let (y, r) = cg_multi(&f, 3, &[b.clone(), b.iter().map(|v| 2.0 * v).collect()], 1e-7, 10);
        assert!(r < 1e-5 && x.iter().zip(&y[0]).all(|(p, q)| (p - q).abs() < 1e-5) && (y[1][2] - 2.0 * y[0][2]).abs() < 1e-5);
    }
}
