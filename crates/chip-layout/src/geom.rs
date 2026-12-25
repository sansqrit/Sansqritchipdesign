//! Integer polygons on a 1 nm grid, booleans, path expansion and hole removal.
use i_overlay::core::{fill_rule::FillRule, overlay::Overlay, overlay_rule::OverlayRule};
use i_overlay::i_float::int::point::IntPoint;

pub type P = IntPoint<i32>;
pub type Contour = Vec<P>;
/// First contour is the outline, the rest are holes.
pub type Shape = Vec<Contour>;

pub fn nm(um: f64) -> i32 {
    (um * 1000.0).round() as i32
}
pub fn pt(x: f64, y: f64) -> P {
    P::new(nm(x), nm(y))
}
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
    let (a, b, c, d) = (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
    vec![[a, b], [c, b], [c, d], [a, d]]
}

/// Quarter-turn placement. Rotation is exact, so a rotated cell stays on grid.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub rot: i32,
}
impl Place {
    pub fn at(&self, p: [f64; 2]) -> [f64; 2] {
        let [x, y] = match self.rot { 90 => [-p[1], p[0]], 180 => [-p[0], -p[1]], 270 => [p[1], -p[0]], _ => p };
        [x + self.x, y + self.y]
    }
    pub fn poly(&self, c: &[[f64; 2]]) -> Contour {
        c.iter().map(|p| { let q = self.at(*p); pt(q[0], q[1]) }).collect()
    }
}

pub fn area2(c: &[P]) -> i64 {
    (0..c.len()).map(|i| { let (a, b) = (c[i], c[(i + 1) % c.len()]); a.x as i64 * b.y as i64 - b.x as i64 * a.y as i64 }).sum()
}
pub fn shape_area_um2(s: &Shape) -> f64 {
    (area2(&s[0]).abs() - s[1..].iter().map(|h| area2(h).abs()).sum::<i64>()) as f64 / 2e6
}
fn ccw(c: &Contour) -> Contour {
    let mut c = c.clone();
    if area2(&c) < 0 {
        c.reverse();
    }
    c
}

/// Union of simple polygons drawn in any orientation, minus another such set.
pub fn difference(a: &[Contour], b: &[Contour]) -> Vec<Shape> {
    bool_op(a, b, OverlayRule::Difference)
}
pub fn union(a: &[Contour]) -> Vec<Shape> {
    bool_op(a, &[], OverlayRule::Subject)
}
pub fn intersect(a: &[Contour], b: &[Contour]) -> Vec<Shape> {
    bool_op(a, b, OverlayRule::Intersect)
}
fn bool_op(a: &[Contour], b: &[Contour], rule: OverlayRule) -> Vec<Shape> {
    let (a, b): (Vec<_>, Vec<_>) = (a.iter().map(ccw).collect(), b.iter().map(ccw).collect());
    Overlay::from_subj_and_clip(&a, &b).overlay(rule, FillRule::NonZero)
}
/// Boolean on shapes that carry holes (outline and holes have opposite winding, so non-zero fill is right).
pub fn shapes_op(a: &[Shape], b: &[Shape], rule: OverlayRule) -> Vec<Shape> {
    let fix = |v: &[Shape]| -> Vec<Shape> {
        v.iter().map(|s| s.iter().enumerate().map(|(i, c)| { let mut c = ccw(c); if i > 0 { c.reverse(); } c }).collect()).collect()
    };
    Overlay::from_subj_and_clip(&fix(a), &fix(b)).overlay(rule, FillRule::NonZero)
}
pub use i_overlay::core::overlay_rule::OverlayRule as Rule;

pub type BBox = [i32; 4];
pub fn bbox<'a>(pts: impl Iterator<Item = &'a P>) -> BBox {
    pts.fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)])
}
pub fn overlaps(a: &BBox, b: &BBox) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// Even-odd point test; points on an edge may fall either way.
pub fn contains(s: &Shape, p: P) -> bool {
    let mut inside = false;
    for c in s {
        for i in 0..c.len() {
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            if (a.y > p.y) != (b.y > p.y) {
                let (dx, dy) = (b.x as i64 - a.x as i64, b.y as i64 - a.y as i64);
                let t = (p.x as i64 - a.x as i64) as i128 * dy as i128 - (p.y as i64 - a.y as i64) as i128 * dx as i128;
                if (t < 0) == (dy > 0) {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

// ── centre lines ────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy)]
pub struct Node {
    pub p: [f64; 2],
    /// Unit normal, stretched at sharp corners so that the width stays right.
    pub n: [f64; 2],
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] { [a[0] - b[0], a[1] - b[1]] }
fn len(a: [f64; 2]) -> f64 { a[0].hypot(a[1]) }

pub fn clean(path: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = vec![];
    for &p in path {
        if out.last().is_some_and(|l| len(sub(p, *l)) < 1e-6) {
            continue;
        }
        while out.len() > 1 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let (u, v) = (sub(b, a), sub(p, b));
            if (u[0] * v[1] - u[1] * v[0]).abs() < 1e-9 * len(u) * len(v) && u[0] * v[0] + u[1] * v[1] > 0.0 { out.pop(); } else { break; }
        }
        out.push(p);
    }
    out
}

/// Round every corner with radius r, or less where the neighbouring segments are too short. Returns the nodes, the
/// true length, and the smallest radius used.
pub fn fillet(path: &[[f64; 2]], r: f64) -> (Vec<Node>, f64, f64) {
    let p = clean(path);
    if p.len() < 2 {
        return (vec![], 0.0, r);
    }
    let dir = |i: usize| { let d = sub(p[i + 1], p[i]); let l = len(d); [d[0] / l, d[1] / l] };
    let mut out = vec![Node { p: p[0], n: [-dir(0)[1], dir(0)[0]] }];
    let (mut total, mut used, mut rmin) = (0.0, 0.0, r);
    for i in 1..p.len() - 1 {
        let (u, v) = (dir(i - 1), dir(i));
        let (l0, l1) = (len(sub(p[i], p[i - 1])), len(sub(p[i + 1], p[i])));
        let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        let k = (turn.abs() / 2.0).tan();
        let room = (if i == 1 { l0 } else { l0 / 2.0 }).min(if i + 2 == p.len() { l1 } else { l1 / 2.0 });
        let rr = r.min(room / k);
        rmin = rmin.min(rr);
        let t = rr * k;
        total += l0 - used - t;
        used = t;
        let s = turn.signum();
        let start = [p[i][0] - u[0] * t, p[i][1] - u[1] * t];
        let c = [start[0] - u[1] * rr * s, start[1] + u[0] * rr * s];
        let n = ((turn.abs() / 0.05).ceil() as usize).max(2);
        for j in 0..=n {
            let a = turn * j as f64 / n as f64;
            let (ca, sa) = (a.cos(), a.sin());
            let d = [u[0] * ca - u[1] * sa, u[0] * sa + u[1] * ca];
            out.push(Node { p: [c[0] + d[1] * rr * s, c[1] - d[0] * rr * s], n: [-d[1], d[0]] });
        }
        total += rr * turn.abs();
    }
    let m = p.len() - 1;
    total += len(sub(p[m], p[m - 1])) - used;
    let d = dir(m - 1);
    out.push(Node { p: p[m], n: [-d[1], d[0]] });
    (out, total, rmin)
}

pub fn strip(nodes: &[Node], width: f64) -> Contour {
    let h = width / 2.0;
    let side = |s: f64| nodes.iter().map(move |n| pt(n.p[0] + n.n[0] * s, n.p[1] + n.n[1] * s));
    let mut c: Contour = side(h).collect();
    c.extend(side(-h).rev());
    c.dedup();
    c
}

// ── holes and vertex limits for stream formats ──────────────────────────────
/// Join each hole to the outline with a zero-width horizontal cut, giving one polygon without holes.
pub fn keyhole(s: &Shape) -> Contour {
    let mut out = s[0].clone();
    let mut holes: Vec<&Contour> = s[1..].iter().collect();
    holes.sort_by_key(|h| std::cmp::Reverse(h.iter().map(|p| p.x).max()));
    for h in holes {
        let k = (0..h.len()).max_by_key(|&i| h[i].x).unwrap();
        let p = h[k];
        // nearest edge to the right on the polygon built so far
        let mut best: Option<(i64, usize, i32)> = None;
        for i in 0..out.len() {
            let (a, b) = (out[i], out[(i + 1) % out.len()]);
            if a.y == b.y || p.y < a.y.min(b.y) || p.y > a.y.max(b.y) {
                continue;
            }
            let x = a.x as f64 + (p.y as f64 - a.y as f64) * (b.x as f64 - a.x as f64) / (b.y as f64 - a.y as f64);
            let xi = x.round() as i32;
            if xi >= p.x && best.is_none_or(|(d, ..)| ((xi - p.x) as i64) < d) {
                best = Some(((xi - p.x) as i64, i, xi));
            }
        }
        let (_, i, x) = best.expect("a hole lies inside its outline");
        let q = P::new(x, p.y);
        let mut ins = vec![q];
        ins.extend((0..=h.len()).map(|j| h[(k + j) % h.len()]));
        ins.push(q);
        out.splice(i + 1..i + 1, ins);
    }
    out.dedup();
    out
}

/// Cut shapes in half until each fits the vertex limit, then remove holes.
pub fn for_stream(shapes: &[Shape], max_vertices: usize) -> Vec<Contour> {
    let mut out = vec![];
    let mut todo: Vec<Shape> = shapes.to_vec();
    while let Some(s) = todo.pop() {
        let n: usize = s.iter().map(|c| c.len() + 2).sum();
        if n <= max_vertices {
            out.push(keyhole(&s));
            continue;
        }
        let b = bbox(s[0].iter());
        let (mx, my) = (((b[0] as i64 + b[2] as i64) / 2) as i32, ((b[1] as i64 + b[3] as i64) / 2) as i32);
        let wide = (b[2] as i64 - b[0] as i64) >= (b[3] as i64 - b[1] as i64);
        let r = |x0, y0, x1, y1| vec![vec![P::new(x0, y0), P::new(x1, y0), P::new(x1, y1), P::new(x0, y1)]];
        let halves = if wide { [r(b[0], b[1], mx, b[3]), r(mx, b[1], b[2], b[3])] } else { [r(b[0], b[1], b[2], my), r(b[0], my, b[2], b[3])] };
        for h in halves {
            todo.extend(shapes_op(std::slice::from_ref(&s), &[h], Rule::Intersect));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sq(x: i32, y: i32, s: i32) -> Contour {
        vec![P::new(x, y), P::new(x + s, y), P::new(x + s, y + s), P::new(x, y + s)]
    }
    #[test]
    fn keyhole_and_split_keep_the_area() {
        let s = difference(&[sq(0, 0, 100_000)], &[sq(10_000, 10_000, 20_000), sq(50_000, 12_000, 20_000), sq(20_000, 60_000, 10_000)]);
        assert_eq!((s.len(), s[0].len()), (1, 4));
        let k = keyhole(&s[0]);
        assert_eq!(area2(&k).abs() / 2, 10_000_000_000 - 900_000_000);
        let parts = for_stream(&s, 12);
        assert!(parts.len() > 1);
        assert_eq!(parts.iter().map(|c| area2(c).abs()).sum::<i64>() / 2, 9_100_000_000);
    }
    #[test]
    fn fillet_length() {
        let (_, l, r) = fillet(&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]], 20.0);
        assert!((l - (160.0 + std::f64::consts::PI * 10.0)).abs() < 1e-9 && r == 20.0);
    }
    #[test]
    fn rotation_is_exact() {
        let p = Place { x: 10.0, y: 20.0, rot: 90 };
        assert_eq!(p.at([1.0, 2.0]), [8.0, 21.0]);
        assert_eq!(Place { rot: 270, ..p }.at([1.0, 2.0]), [12.0, 19.0]);
    }
}
