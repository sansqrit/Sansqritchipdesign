//! Rectilinear router: A* over a sparse grid that contains the exact pin coordinates. Other wires may be crossed only
//! at right angles and away from bends, which is what an airbridge crossover needs.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub type R = [f64; 4];
#[derive(Debug, Clone, Copy)]
pub struct Segment {
    pub a: [f64; 2],
    pub b: [f64; 2],
}

pub struct World<'a> {
    pub die: R,
    pub blocks: &'a [R],
    pub wires: &'a [Segment],
    /// Clearance from a block edge to a centre line.
    pub clear: f64,
    /// Closest parallel approach of two centre lines.
    pub near: f64,
    /// Straight length needed on both sides of a crossing.
    pub cross: f64,
    pub stub: f64,
}

fn dir(d: i32) -> [f64; 2] {
    match d.rem_euclid(360) { 0 => [1.0, 0.0], 90 => [0.0, 1.0], 180 => [-1.0, 0.0], _ => [0.0, -1.0] }
}
const D: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

pub fn route(w: &World, a: [f64; 2], da: i32, b: [f64; 2], db: i32) -> Option<Vec<[f64; 2]>> {
    // aligned pins that face each other need no search
    let (ua, ub) = (dir(da), dir(db));
    let s = [a[0] + ua[0] * w.stub, a[1] + ua[1] * w.stub];
    let e = [b[0] + ub[0] * w.stub, b[1] + ub[1] * w.stub];
    for (margin, pitch) in [(600.0, 30.0), (2500.0, 50.0), (1e9, 80.0)] {
        if let Some(p) = search(w, a, b, s, da, e, db, margin, pitch) {
            return Some(p);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn search(w: &World, a: [f64; 2], b: [f64; 2], s: [f64; 2], da: i32, e: [f64; 2], db: i32, margin: f64, pitch: f64) -> Option<Vec<[f64; 2]>> {
    let lo = |k: usize| (s[k].min(e[k]) - margin).max(w.die[k] + w.clear);
    let hi = |k: usize| (s[k].max(e[k]) + margin).min(w.die[k + 2] - w.clear);
    let axis = |k: usize| -> Vec<f64> {
        let (l, h) = (lo(k), hi(k));
        let mut v: Vec<f64> = vec![s[k], e[k]];
        let mut x = l;
        while x <= h {
            if (x - s[k]).abs() > 12.0 && (x - e[k]).abs() > 12.0 {
                v.push(x);
            }
            x += pitch;
        }
        v.sort_by(f64::total_cmp);
        v.dedup_by(|p, q| (*p - *q).abs() < 1e-9);
        v
    };
    let (xs, ys) = (axis(0), axis(1));
    let (nx, ny) = (xs.len(), ys.len());
    if nx * ny > 3_000_000 {
        return None;
    }
    // bit 1: no horizontal motion or turns (a horizontal wire is near); bit 2: same for vertical; bit 4: blocked
    let mut mask = vec![0u8; nx * ny];
    let mut paint = |r: R, bit: u8, free_near_pins: bool| {
        let (i0, i1) = (xs.partition_point(|x| *x <= r[0]), xs.partition_point(|x| *x < r[2]));
        let (j0, j1) = (ys.partition_point(|y| *y <= r[1]), ys.partition_point(|y| *y < r[3]));
        for j in j0..j1 {
            for i in i0..i1 {
                let d = |p: [f64; 2]| (xs[i] - p[0]).abs().max((ys[j] - p[1]).abs());
                if !(free_near_pins && (d(a) < 170.0 || d(b) < 170.0)) {
                    mask[j * nx + i] |= bit;
                }
            }
        }
    };
    let grow = |r: R, x: f64, y: f64| [r[0] - x, r[1] - y, r[2] + x, r[3] + y];
    for r in w.blocks {
        paint(grow(*r, w.clear, w.clear), 4, false);
    }
    for g in w.wires {
        let r = [g.a[0].min(g.b[0]), g.a[1].min(g.b[1]), g.a[0].max(g.b[0]), g.a[1].max(g.b[1])];
        let horizontal = r[2] - r[0] >= r[3] - r[1];
        let (near, cross) = if horizontal { (grow(r, w.cross, w.near), grow(r, w.cross, w.cross)) } else { (grow(r, w.near, w.cross), grow(r, w.cross, w.cross)) };
        let bit = if horizontal { 1 } else { 2 };
        paint(near, bit, false);
        paint(cross, bit, true);
        // no crossing right at a wire's ends or corners
        for p in [g.a, g.b] {
            paint([p[0] - w.near, p[1] - w.near, p[0] + w.near, p[1] + w.near], 4, true);
        }
    }
    let find = |v: &[f64], x: f64| v.iter().position(|y| (y - x).abs() < 1e-9);
    let (si, sj, ei, ej) = (find(&xs, s[0])?, find(&ys, s[1])?, find(&xs, e[0])?, find(&ys, e[1])?);
    let start_d = (da.rem_euclid(360) / 90) as usize;
    let end_d = ((db + 180).rem_euclid(360) / 90) as usize;
    let id = |i: usize, j: usize, d: usize| (j * nx + i) * 4 + d;
    let mut dist = vec![f32::INFINITY; nx * ny * 4];
    let mut from = vec![u32::MAX; nx * ny * 4];
    let mut heap = BinaryHeap::new();
    let h = |i: usize, j: usize| (xs[i] - e[0]).abs() + (ys[j] - e[1]).abs();
    let key = |f: f64| Reverse((f * 16.0) as u64);
    let st = id(si, sj, start_d);
    dist[st] = 0.0;
    heap.push((key(h(si, sj)), st));
    let goal = id(ei, ej, end_d);
    while let Some((_, u)) = heap.pop() {
        if u == goal {
            let mut path = vec![b, e];
            let mut c = u;
            while c != st {
                c = from[c] as usize;
                path.push([xs[(c / 4) % nx], ys[c / 4 / nx]]);
            }
            path.push(a);
            path.reverse();
            return Some(crate::geom::clean(&path));
        }
        let (d, i, j) = (u % 4, (u / 4) % nx, u / 4 / nx);
        let du = dist[u] as f64;
        let here = mask[j * nx + i];
        for (nd, step) in D.iter().enumerate() {
            if (nd + 2) % 4 == d {
                continue;
            }
            let turn = nd != d;
            if turn && here & 3 != 0 {
                continue;
            }
            let (ni, nj) = (i as i32 + step[0], j as i32 + step[1]);
            if ni < 0 || nj < 0 || ni >= nx as i32 || nj >= ny as i32 {
                continue;
            }
            let (ni, nj) = (ni as usize, nj as usize);
            let m = mask[nj * nx + ni];
            let along = if step[0] != 0 { 1 } else { 2 };
            if m & 4 != 0 || m & along != 0 || here & along != 0 {
                continue;
            }
            let l = (xs[ni] - xs[i]).abs() + (ys[nj] - ys[j]).abs();
            let c = du + l + if turn { 80.0 } else { 0.0 } + if m & 3 != 0 { 60.0 } else { 0.0 };
            let v = id(ni, nj, nd);
            if (c as f32) < dist[v] {
                dist[v] = c as f32;
                from[v] = u as u32;
                heap.push((key(c + h(ni, nj)), v));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world<'a>(blocks: &'a [R], wires: &'a [Segment]) -> World<'a> {
        World { die: [0.0, 0.0, 5000.0, 5000.0], blocks, wires, clear: 25.0, near: 30.0, cross: 60.0, stub: 50.0 }
    }
    #[test]
    fn goes_around_blocks() {
        let b = [[900.0, 500.0, 1100.0, 1500.0]];
        let p = route(&world(&b, &[]), [500.0, 1000.0], 0, [1500.0, 1000.0], 180).unwrap();
        for s in p.windows(2) {
            assert!(s[0][0] == s[1][0] || s[0][1] == s[1][1], "axis aligned");
            let (lo, hi) = ([s[0][0].min(s[1][0]), s[0][1].min(s[1][1])], [s[0][0].max(s[1][0]), s[0][1].max(s[1][1])]);
            assert!(hi[0] <= 875.0 || lo[0] >= 1125.0 || hi[1] <= 475.0 || lo[1] >= 1525.0, "{s:?}");
        }
    }
    #[test]
    fn crosses_wires_squarely_or_not_at_all() {
        let w = [Segment { a: [1000.0, 0.0], b: [1000.0, 5000.0] }];
        let p = route(&world(&[], &w), [500.0, 1000.0], 0, [1500.0, 1400.0], 180).unwrap();
        let s = p.windows(2).find(|s| (s[0][0] < 1000.0) != (s[1][0] < 1000.0)).unwrap();
        assert_eq!(s[0][1], s[1][1]);
        assert!(s[0][0] <= 940.0 && s[1][0] >= 1060.0, "{p:?}");
    }
    #[test]
    fn reports_failure() {
        let b = [[1000.0, 0.0, 1100.0, 5000.0]];
        assert!(route(&world(&b, &[]), [500.0, 1000.0], 0, [1500.0, 1000.0], 180).is_none());
    }
}
