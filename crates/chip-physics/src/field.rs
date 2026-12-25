//! Quasi-static field solver for thin metal on a deep substrate, by the method of moments.
//!
//! For charge lying on the boundary between vacuum and a dielectric half-space, the potential on that plane is
//! exactly q / (4 pi eps_bar r) with eps_bar = eps0 (1 + er) / 2. Only the metal is meshed. Metal thickness and the
//! finite substrate depth are neglected; docs/VALIDATION.md quantifies both.
use crate::{math, EPS0, PI};
use rayon::prelude::*;
use serde::Serialize;

const MAX_PANELS: usize = 8000;
pub type Rect = [f64; 4]; // x0, y0, x1, y1 in micrometres

#[derive(Debug, Clone, Serialize)]
pub struct CapResult {
    /// Maxwell capacitance matrix in farads between the named conductors; ground is the reference.
    pub c: Vec<Vec<f64>>,
    /// Relative change of the largest diagonal element between the last two meshes.
    pub mesh_change: f64,
    pub panels: usize,
    pub residual: f64,
}

/// Integral of 1/r over a rectangle seen from a point in the same plane; dx, dy are corner offsets.
fn rect_potential(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let f = |x: f64, y: f64| {
        let a = if x == 0.0 { 0.0 } else { x * (y / x.abs()).asinh() };
        let b = if y == 0.0 { 0.0 } else { y * (x / y.abs()).asinh() };
        a + b
    };
    f(x1, y1) - f(x0, y1) - f(x1, y0) + f(x0, y0)
}

/// Panels on metal, each tagged with its conductor (`conductors.len()` = ground). Panels are thin across a metal edge,
/// where charge crowds, long along it, and grow with distance from it.
fn mesh(conductors: &[Vec<Rect>], etch: &[Rect], frame: Rect, hmin: f64, hmax: f64) -> Vec<(Rect, usize)> {
    let all = || conductors.iter().flatten().chain(etch.iter()).chain(std::iter::once(&frame));
    let lines = |i: usize| {
        let mut v: Vec<f64> = all().flat_map(|r| [r[i], r[i + 2]]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    let (xs, ys) = (lines(0), lines(1));
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let inside = |r: &Rect, x: f64, y: f64| x > r[0] && x < r[2] && y > r[1] && y < r[3];
    const NONE: usize = usize::MAX;
    let mut own = vec![NONE; nx * ny];
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = (0.5 * (xs[i] + xs[i + 1]), 0.5 * (ys[j] + ys[j + 1]));
            own[j * nx + i] = match conductors.iter().position(|c| c.iter().any(|r| inside(r, x, y))) {
                Some(k) => k,
                None if !inside(&frame, x, y) || etch.iter().any(|r| inside(r, x, y)) => NONE,
                None => conductors.len(),
            };
        }
    }
    let at = |i: i64, j: i64| if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 { NONE } else { own[j as usize * nx + i as usize] };
    // metal edges: (fixed coordinate, from, to)
    let (mut vert, mut horiz) = (vec![], vec![]);
    for j in 0..=ny as i64 {
        for i in 0..=nx as i64 {
            if j < ny as i64 && at(i - 1, j) != at(i, j) { vert.push((xs[i as usize], ys[j as usize], ys[j as usize + 1])); }
            if i < nx as i64 && at(i, j - 1) != at(i, j) { horiz.push((ys[j as usize], xs[i as usize], xs[i as usize + 1])); }
        }
    }
    // merge equal neighbours into the largest rectangles a greedy sweep finds
    let mut taken = vec![false; nx * ny];
    let mut todo: Vec<(Rect, usize)> = vec![];
    for j in 0..ny {
        for i in 0..nx {
            let k = own[j * nx + i];
            if k == NONE || taken[j * nx + i] { continue; }
            let free = |i: usize, j: usize| own[j * nx + i] == k && !taken[j * nx + i];
            let mut i1 = i + 1;
            while i1 < nx && free(i1, j) { i1 += 1; }
            let mut j1 = j + 1;
            while j1 < ny && (i..i1).all(|q| free(q, j1)) { j1 += 1; }
            for b in j..j1 { for a in i..i1 { taken[b * nx + a] = true; } }
            todo.push(([xs[i], ys[j], xs[i1], ys[j1]], k));
        }
    }
    let gap = |lo: f64, hi: f64, a: f64, b: f64| (a - hi).max(lo - b).max(0.0);
    let mut out = vec![];
    while let Some((r, k)) = todo.pop() {
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        let near = |e: &[(f64, f64, f64)], lo: f64, hi: f64, s0: f64, s1: f64| {
            e.iter().map(|(c, a, b)| gap(lo, hi, *c, *c).hypot(gap(s0, s1, *a, *b))).fold(f64::INFINITY, f64::min)
        };
        let limit = |d: f64| (hmin + 0.8 * d).min(hmax);
        let (fx, fy) = (w / limit(near(&vert, r[0], r[2], r[1], r[3])), h / limit(near(&horiz, r[1], r[3], r[0], r[2])));
        if fx.max(fy) <= 1.001 {
            out.push((r, k));
        } else if fx >= fy {
            let m = 0.5 * (r[0] + r[2]);
            todo.push(([r[0], r[1], m, r[3]], k));
            todo.push(([m, r[1], r[2], r[3]], k));
        } else {
            let m = 0.5 * (r[1] + r[3]);
            todo.push(([r[0], r[1], r[2], m], k));
            todo.push(([r[0], m, r[2], r[3]], k));
        }
    }
    out
}
/// `conductors`: rectangles of each floating conductor. `etch`: rectangles where the ground metal is removed.
/// `frame`: extent of the ground plane that is kept around the structure.
fn solve_once(conductors: &[Vec<Rect>], etch: &[Rect], frame: Rect, er: f64, hmin: f64, hmax: f64) -> Option<(Vec<Vec<f64>>, usize, f64)> {
    let cells = mesh(conductors, etch, frame, hmin, hmax);
    let nc = conductors.len();
    let n = cells.len();
    if n == 0 || n > MAX_PANELS {
        return None;
    }
    // Mean potential coefficient between panels i and j, symmetrised, scaled to a unit diagonal.
    let own: Vec<f64> = cells.iter().map(|(r, _)| {
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        1.0 / (rect_potential(-w / 2.0, -h / 2.0, w / 2.0, h / 2.0) / (w * h)).sqrt()
    }).collect();
    let seen = |j: usize, dx: f64, dy: f64| {
        let q = &cells[j].0;
        let (hw, hh) = (0.5 * (q[2] - q[0]), 0.5 * (q[3] - q[1]));
        rect_potential(dx - hw, dy - hh, dx + hw, dy + hh) / (4.0 * hw * hh)
    };
    let mid: Vec<(f64, f64, f64)> = cells.iter().map(|(r, _)| (0.5 * (r[0] + r[2]), 0.5 * (r[1] + r[3]), (r[2] - r[0]).powi(2) + (r[3] - r[1]).powi(2))).collect();
    let mut a = vec![0f32; n * n];
    a.par_chunks_mut(n).enumerate().for_each(|(i, row)| {
        let (px, py, si) = mid[i];
        for (j, v) in row.iter_mut().enumerate().skip(i) {
            let (qx, qy, sj) = mid[j];
            let (dx, dy) = (qx - px, qy - py);
            let d2 = dx * dx + dy * dy;
            let p = if i == j { 1.0 / (own[i] * own[i]) } else if d2 > 30.0 * si.max(sj) { 1.0 / d2.sqrt() } else { 0.5 * (seen(j, dx, dy) + seen(i, dx, dy)) };
            *v = (p * own[i] * own[j]) as f32;
        }
    });
    for i in 0..n {
        for j in 0..i {
            a[i * n + j] = a[j * n + i];
        }
    }
    let scale = 4.0 * PI * EPS0 * 0.5 * (1.0 + er) * 1e-6; // 1e-6: micrometres to metres
    let b: Vec<Vec<f64>> = (0..nc).map(|k| cells.iter().zip(&own).map(|((_, o), d)| if *o == k { *d } else { 0.0 }).collect()).collect();
    let (q, res) = math::cg_multi(&a, n, &b, 3e-6, 600);
    let mut c = vec![vec![0.0; nc]; nc];
    for k in 0..nc {
        for ((qi, d), (_, o)) in q[k].iter().zip(&own).zip(&cells) {
            if *o < nc {
                c[*o][k] += qi * d * scale;
            }
        }
    }    for i in 0..nc {
        for j in 0..i {
            let m = 0.5 * (c[i][j] + c[j][i]);
            c[i][j] = m;
            c[j][i] = m;
        }
    }
    Some((c, n, res))
}

/// Capacitance matrix with one mesh refinement and linear extrapolation in the edge cell size.
pub fn capacitance(conductors: &[Vec<Rect>], etch: &[Rect], frame: Rect, er: f64) -> Result<CapResult, String> {
    capacitance_mesh(conductors, etch, frame, er, 4.0, 45.0)
}
pub fn capacitance_mesh(conductors: &[Vec<Rect>], etch: &[Rect], frame: Rect, er: f64, hmin: f64, hmax: f64) -> Result<CapResult, String> {
    let too_big = || "the structure needs more mesh than the built-in solver allows (8000 panels)".to_string();
    let coarse = solve_once(conductors, etch, frame, er, 2.0 * hmin, 1.4 * hmax).ok_or_else(too_big)?;
    let fine = solve_once(conductors, etch, frame, er, hmin, hmax).ok_or_else(too_big)?;
    let n = conductors.len();
    let mut change = 0.0f64;
    let c = (0..n).map(|i| (0..n).map(|j| 2.0 * fine.0[i][j] - coarse.0[i][j]).collect()).collect();
    for i in 0..n {
        change = change.max(((fine.0[i][i] - coarse.0[i][i]) / fine.0[i][i]).abs());
    }
    if fine.2 > 1e-4 {
        return Err(format!("field solver did not converge (residual {:.1e})", fine.2));
    }
    Ok(CapResult { c, mesh_change: change, panels: fine.1, residual: fine.2 })
}

/// Per-length capacitance matrix (F/m) of parallel strips on the interface. `strips` = (x0, x1, conductor);
/// conductor 0 is ground. Units of x cancel.
pub fn strips_2d(strips: &[(f64, f64, usize)], er: f64, per_strip: usize) -> Vec<Vec<f64>> {
    let nc = strips.iter().map(|s| s.2).max().unwrap_or(0);
    let mut p: Vec<(f64, f64, usize)> = vec![];
    for &(a, b, k) in strips {
        for i in 0..per_strip {
            let t = |i: usize| a + (b - a) * 0.5 * (1.0 - (PI * i as f64 / per_strip as f64).cos());
            p.push((t(i), t(i + 1), k));
        }
    }
    let n = p.len();
    let lnint = |u: f64| if u == 0.0 { 0.0 } else { u * u.abs().ln() - u };
    // unknowns: charge per panel, then the free reference potential; last equation: total charge is zero
    let m = n + 1;
    let mut a = vec![0.0; m * m];
    let eb = EPS0 * 0.5 * (1.0 + er);
    for i in 0..n {
        let x = 0.5 * (p[i].0 + p[i].1);
        for j in 0..n {
            a[i * m + j] = -(lnint(p[j].1 - x) - lnint(p[j].0 - x)) / (p[j].1 - p[j].0) / (2.0 * PI);
        }
        a[i * m + n] = 1.0;
        a[n * m + i] = 1.0;
    }
    let rhs = (1..=nc).map(|k| (0..m).map(|i| if i < n && p[i].2 == k { 1.0 } else { 0.0 }).collect()).collect();
    let q = math::solve_dense(a, m, rhs).expect("strip system is regular");
    let mut c = vec![vec![0.0; nc]; nc];
    for k in 0..nc {
        for i in 0..n {
            if p[i].2 > 0 {
                c[p[i].2 - 1][k] += q[k][i] * eb;
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Isolated square plate in vacuum: C = 0.3667 * 4 pi eps0 * side (Read 1997: 0.36678).
    #[test]
    fn square_plate() {
        let side = 100.0;
        let r = capacitance_mesh(&[vec![[0.0, 0.0, side, side]]], &[[-1.0, -1.0, 101.0, 101.0]], [-1.0, -1.0, 101.0, 101.0], 1.0, 1.0, 8.0).unwrap();
        let exact = 0.36678 * 4.0 * PI * EPS0 * side * 1e-6;
        assert!((r.c[0][0] / exact - 1.0).abs() < 0.005, "{} vs {exact}", r.c[0][0]);
    }
    /// A long CPW cut from the 3D solver must reproduce the conformal-mapping capacitance per length.
    #[test]
    fn cpw_from_3d_and_2d_solvers() {
        let (w, g, er) = (10.0, 6.0, 11.9);
        let k = w / (w + 2.0 * g);
        let exact = 2.0 * EPS0 * (1.0 + er) * math::ellip_k(k) / math::ellip_k((1.0 - k * k).sqrt());
        let c2 = |n| strips_2d(&[(-1500.0, -w / 2.0 - g, 0), (-w / 2.0, w / 2.0, 1), (w / 2.0 + g, 1500.0, 0)], er, n)[0][0] / exact - 1.0;
        let e = [c2(40), c2(80), c2(160)];
        assert!(e[2].abs() < 0.003 && e[1].abs() < 0.6 * e[0].abs() && e[2].abs() < 0.6 * e[1].abs(), "2D errors {e:?}");
        let line = |l: f64| {
            capacitance_mesh(&[vec![[0.0, -w / 2.0, l, w / 2.0]]], &[[-g, -w / 2.0 - g, l + g, w / 2.0 + g]], [-90.0, -90.0, l + 90.0, 90.0], er, 1.0, 40.0).unwrap().c[0][0]
        };
        let c3 = (line(900.0) - line(500.0)) / 400e-6; // end effects cancel
        assert!((c3 / exact - 1.0).abs() < 0.015, "3D {c3:e} vs {exact:e}");
    }
}
