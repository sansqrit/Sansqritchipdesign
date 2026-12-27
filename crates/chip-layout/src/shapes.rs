//! Curved and freely drawn superconducting parts: concentric transmon, interdigital capacitor, and shapes from mask files.
//! The field solver works on rectangles, so curves enter it as fine horizontal slabs of the same area.
use crate::cells::{entry, param, Cell, FieldProblem, JjSite, Pin, Poly};
use crate::geom::{self, rect, Contour, Place, Rule, Shape, P};
use chip_core::{bad, Component, Drawing, DrawingPin, Kind, Options, Result};
use chip_physics::field::Rect;
use std::collections::BTreeSet;

/// Heights at which to cut: every horizontal edge, and steps of at most `step` nm where an edge is slanted.
fn cuts(all: &[&[Shape]], step: i32) -> Vec<i32> {
    let edges: Vec<(P, P)> = all.iter().flat_map(|s| s.iter()).flatten().flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()]))).collect();
    let mut ys: Vec<i32> = edges.iter().filter(|(a, b)| a.y == b.y && (a.x - b.x).abs() > 1000).map(|e| e.0.y).collect();
    let b = geom::bbox(edges.iter().map(|e| &e.0));
    ys.extend([b[1], b[3]]);
    ys.sort();
    ys.dedup();
    let mut out = vec![];
    for w in ys.windows(2) {
        let slanted = edges.iter().any(|(a, b)| a.x != b.x && a.y != b.y && a.y.min(b.y) < w[1] && a.y.max(b.y) > w[0]);
        let n = if slanted { ((w[1] - w[0]) as f64 / step as f64).ceil() as i64 } else { 1 };
        out.extend((0..n).map(|i| (w[0] as i64 + (w[1] - w[0]) as i64 * i / n) as i32));
    }
    out.extend(ys.last());
    out
}
/// Rectangles, um, that stand in for the shapes between the given heights. Each slab has the width of the shape at half height.
fn slabs(shapes: &[Shape], cuts: &[i32]) -> Vec<Rect> {
    let mut out: Vec<Rect> = vec![];
    let mut open: Vec<usize> = vec![];
    for w in cuts.windows(2) {
        let y = 0.5 * (w[0] as f64 + w[1] as f64);
        let mut next = vec![];
        for s in shapes {
            let mut x: Vec<f64> = s.iter().flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()]))).filter(|(a, b)| (a.y as f64 > y) != (b.y as f64 > y))
                .map(|(a, b)| a.x as f64 + (y - a.y as f64) * (b.x - a.x) as f64 / (b.y - a.y) as f64).map(|x| (x / 250.0).round() / 4.0).collect();
            x.sort_by(f64::total_cmp);
            for p in x.chunks_exact(2).filter(|p| p[1] > p[0]) {
                let (y0, y1) = (w[0] as f64 / 1000.0, w[1] as f64 / 1000.0);
                match open.iter().find(|&&i| out[i][0] == p[0] && out[i][2] == p[1]) {
                    Some(&i) => { out[i][3] = y1; next.push(i); }
                    None => { out.push([p[0], y0, p[1], y1]); next.push(out.len() - 1); }
                }
            }
        }
        open = next;
    }
    out
}
const HERE: Place = Place { x: 0.0, y: 0.0, rot: 0 };
fn area(p: &[Poly]) -> Vec<Shape> { geom::union(&p.iter().map(|q| HERE.poly(q)).collect::<Vec<_>>()) }

/// Points on a circle, angles in degrees. Arcs that start on multiples of 5 share their points, so they join without a step.
fn arc(r: f64, a0: f64, a1: f64) -> Poly {
    let n = ((a1 - a0).abs() / 5.0).ceil().max(2.0) as usize;
    (0..=n).map(|i| { let a = (a0 + (a1 - a0) * i as f64 / n as f64).rem_euclid(360.0).to_radians(); [r * a.cos(), r * a.sin()] }).collect()
}
fn sector(r0: f64, r1: f64, a0: f64, a1: f64) -> Poly {
    let mut p = arc(r1, a0, a1);
    p.extend(arc(r0, a1, a0));
    p
}

/// Disc and ring joined by one junction, both floating in an opening of the ground plane.
pub fn concentric(c: &Component, o: &Options, used: &BTreeSet<String>) -> Result<(Cell, Vec<JjSite>)> {
    let q = |k| param(c, k);
    let (ri, g, rw) = (q("island_diameter") / 2.0, q("ring_gap"), q("ring_width"));
    let (r0, r1) = (ri + g, ri + g + rw);
    let (s, half, thick) = (q("coupler_spacing"), q("coupler_angle") / 2.0, 15.0);
    let (cw, gap) = (o.cpw_width / 2.0, o.cpw_gap);
    let h = r1 + q("pocket_margin").max(s + thick + 20.0);
    let mut cell = Cell::default();
    let ring = [sector(r0, r1, -95.0, 90.0), sector(r0, r1, 85.0, 270.0)];
    let mut parts: Vec<(&'static str, Vec<Poly>)> = vec![("pad1", ring.to_vec()), ("pad2", vec![{ let mut d = arc(ri, 0.0, 360.0); d.pop(); d }])];
    cell.probes.push(("pad1".into(), [(r0 + r1) / 2.0, 0.0]));
    cell.probes.push(("pad2".into(), [0.0, 0.0]));
    for (name, dir) in [("ro", 90), ("e", 0), ("s", 270), ("w", 180)] {
        if !used.contains(name) { continue; }
        let pl = Place { x: 0.0, y: 0.0, rot: dir };
        let turn = |p: Poly| -> Poly { p.iter().map(|x| pl.at(*x)).collect() };
        parts.push((name, vec![turn(sector(r1 + s, r1 + s + thick, -half, half)), turn(rect(r1 + s + thick - 4.0, -cw, h, cw))]));
        cell.pins.push(Pin { name, at: pl.at([h, 0.0]), dir });
        cell.probes.push((name.into(), pl.at([r1 + s + thick / 2.0, 0.0])));
    }
    cell.gap.push(rect(-h, -h, h, h));
    let mut f = FieldProblem { etch: vec![[-h, -h, h, h]], frame: [-h - 110.0, -h - 110.0, h + 110.0, h + 110.0], ..Default::default() };
    if used.contains("drive") {
        // through the wall, clear of the west pin, on a 10 um grid so that a line can meet it straight
        let y = -(0.065 * h).round() * 10.0;
        let tip = -h - q("drive_distance") - gap;
        let end = tip - 40.0;
        parts.push(("drive", vec![rect(end, y - cw, tip, y + cw)]));
        cell.gap.push(rect(end, y - cw - gap, tip + gap, y + cw + gap));
        f.etch.push([end, y - cw - gap, tip + gap, y + cw + gap]);
        f.frame[0] = end - 90.0;
        cell.pins.push(Pin { name: "drive", at: [end, y], dir: 180 });
        cell.probes.push(("drive".into(), [tip - 20.0, y]));
    }
    let solid: Vec<Vec<Shape>> = parts.iter().map(|p| area(&p.1)).collect();
    let step = (h * 1000.0 / 50.0).max(6000.0) as i32;
    let ys = cuts(&solid.iter().map(|s| s.as_slice()).collect::<Vec<_>>(), step);
    for ((name, poly), s) in parts.into_iter().zip(&solid) {
        f.names.push(name.into());
        f.conductors.push(slabs(s, &ys));
        cell.metal.extend(poly);
    }
    cell.field = Some(f);
    Ok((cell, vec![JjSite { at: [0.0, -ri], dir: [0.0, -1.0], gap: g }]))
}

/// Two combs whose fingers interlock: a capacitor in series with a line.
pub fn capacitor(c: &Component, o: &Options) -> Cell {
    let q = |k| param(c, k);
    let (n, l, w, g, wall) = (q("fingers").round() as usize, q("finger_length") / 2.0, q("finger_width"), q("finger_gap"), q("ground_gap"));
    let (cw, bar) = (o.cpw_width / 2.0, 10.0);
    let h = (n as f64 * w + (n as f64 - 1.0) * g) / 2.0;
    let x = l + g + bar + wall;
    let bh = h.max(cw);
    let mut sides: [Vec<Rect>; 2] = [vec![[-x, -cw, -l - g - bar, cw], [-l - g - bar, -bh, -l - g, bh]], vec![[l + g + bar, -cw, x, cw], [l + g, -bh, l + g + bar, bh]]];
    for i in 0..n {
        let y = -h + i as f64 * (w + g);
        sides[i % 2].push(if i % 2 == 0 { [-l - g, y, l, y + w] } else { [-l, y, l + g, y + w] });
    }
    let open = [-x, -bh - wall, x, bh + wall];
    Cell {
        metal: sides.iter().flatten().map(|r| rect(r[0], r[1], r[2], r[3])).collect(),
        gap: vec![rect(open[0], open[1], open[2], open[3])],
        pins: vec![Pin { name: "a", at: [-x, 0.0], dir: 180 }, Pin { name: "b", at: [x, 0.0], dir: 0 }],
        probes: vec![("a".into(), [-l - g - bar / 2.0, 0.0]), ("b".into(), [l + g + bar / 2.0, 0.0])],
        field: Some(FieldProblem { names: vec!["a".into(), "b".into()], conductors: sides.to_vec(), etch: vec![open], frame: [open[0] - 110.0, open[1] - 110.0, open[2] + 110.0, open[3] + 110.0] }),
        ..Default::default()
    }
}

// ── own shapes ──────────────────────────────────────────────────────────────
fn boxed(b: geom::BBox) -> Contour { vec![P::new(b[0], b[1]), P::new(b[2], b[1]), P::new(b[2], b[3]), P::new(b[0], b[3])] }
fn grown(b: geom::BBox, by: i32) -> geom::BBox { [b[0] - by, b[1] - by, b[2] + by, b[3] + by] }
const MAX_PIECES: usize = 40;

/// A drawing as a cell. Second value: groups of pins that sit on one piece of metal.
pub fn drawing(c: &Component, d: &Drawing, o: &Options) -> Result<(Cell, Vec<Vec<&'static str>>)> {
    let etch = geom::union(&d.etch.iter().map(|p| HERE.poly(p)).collect::<Vec<_>>());
    if etch.is_empty() { return bad(format!("{}: the drawing is empty", c.id)); }
    let under = o.cpw_width / 2.0 + o.cpw_gap;
    let mut cell = Cell::default();
    let filled: Vec<Contour> = etch.iter().map(|s| s[0].clone()).collect();
    let um = |c: &Contour| -> Poly { c.iter().map(|p| [p.x as f64 / 1000.0, p.y as f64 / 1000.0]).collect() };
    cell.gap = filled.iter().map(um).collect();
    let solid = geom::shapes_op(&geom::union(&filled), &etch, Rule::Difference);
    cell.metal = solid.iter().map(|s| um(&geom::keyhole(s))).collect();
    // each line end is closed by a short gap, as an unconnected pin is on the chip
    let ends: Vec<Contour> = d.pins.iter().map(|p| Place { x: p.x, y: p.y, rot: p.dir }.poly(&rect(0.0, -under, o.cpw_gap, under))).collect();
    let closed = geom::shapes_op(&etch, &geom::union(&ends), Rule::Union);
    let frame = grown(geom::bbox(closed.iter().flatten().flatten()), 110_000);
    let pieces = geom::shapes_op(&[vec![boxed(frame)]], &closed, Rule::Difference);
    let islands: Vec<Shape> = pieces.into_iter().filter(|s| geom::bbox(s[0].iter()) != frame).collect();
    if islands.len() > MAX_PIECES { return bad(format!("{}: the drawing has {} separate pieces of metal; {MAX_PIECES} are supported", c.id, islands.len())); }
    let mut names: Vec<String> = (1..=islands.len()).map(|i| format!("m{i}")).collect();
    let mut groups: Vec<Vec<&'static str>> = vec![vec![]; islands.len()];
    for p in &d.pins {
        let name = entry(Kind::Shape).pins.iter().find(|x| x.0 == p.p).ok_or_else(|| chip_core::ChipError::Invalid(format!("{}: pins of a drawing are called p1 to p8, not '{}'", c.id, p.p)))?.0;
        let inner = Place { x: p.x, y: p.y, rot: p.dir }.at([-0.5, 0.0]);
        let Some(i) = islands.iter().position(|s| geom::contains(s, geom::pt(inner[0], inner[1]))) else { return bad(format!("{}: pin {} does not sit at the end of a separate piece of metal", c.id, p.p)) };
        if groups[i].is_empty() { names[i] = name.into(); }
        groups[i].push(name);
        cell.pins.push(Pin { name, at: [p.x, p.y], dir: p.dir });
    }
    if !islands.is_empty() {
        let opening = geom::shapes_op(&closed, &islands, Rule::Union);
        let size = (frame[2] - frame[0]).max(frame[3] - frame[1]) - 220_000;
        let ys = cuts(&[&islands, &opening], (size / 56).max(6000));
        let conductors: Vec<Vec<Rect>> = islands.iter().map(|s| slabs(std::slice::from_ref(s), &ys)).collect();
        for (name, r) in names.iter().zip(&conductors) {
            // the roundest slab gives the safest point to test for metal
            let Some(b) = r.iter().max_by(|a, b| (a[2] - a[0]).min(a[3] - a[1]).total_cmp(&(b[2] - b[0]).min(b[3] - b[1]))) else { return bad(format!("{}: a piece of metal in the drawing is thinner than the solver can use", c.id)) };
            cell.probes.push((name.clone(), [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]));
        }
        cell.field = Some(FieldProblem { names, conductors, etch: slabs(&opening, &ys), frame: frame.map(|v| v as f64 / 1000.0) });
    }
    Ok((cell, groups.into_iter().filter(|g| g.len() > 1).collect()))
}

/// Make a drawing from the polygons of one mask layer. `metal`: the layer shows metal that stays instead of metal that is
/// removed. Lines that leave the drawing at its edge become pins.
pub fn import(polygons: &[Contour], metal: bool, source: &str) -> std::result::Result<Drawing, String> {
    let mut s = geom::union(polygons);
    if s.is_empty() { return Err("this layer has no shapes".into()); }
    let b = geom::bbox(s.iter().flatten().flatten());
    let (w, h) = ((b[2] - b[0]) as f64 / 1000.0, (b[3] - b[1]) as f64 / 1000.0);
    if w > chip_core::MAX_DRAWING_UM || h > chip_core::MAX_DRAWING_UM { return Err(format!("the shape is {w:.0} x {h:.0} um; {} um is the largest size", chip_core::MAX_DRAWING_UM)); }
    if metal {
        s = geom::shapes_op(&[vec![boxed(b)]], &s, Rule::Difference);
        if s.is_empty() { return Err("this layer is solid metal without any gap; it may show removed metal instead".into()); }
    }
    let b = geom::bbox(s.iter().flatten().flatten());
    let (mx, my) = (((b[0] as i64 + b[2] as i64) / 2) as i32, ((b[1] as i64 + b[3] as i64) / 2) as i32);
    s.iter_mut().flatten().flatten().for_each(|p| { p.x -= mx; p.y -= my; });
    let b = geom::bbox(s.iter().flatten().flatten());
    let um = |v: i32| v as f64 / 1000.0;
    let etch: Vec<Poly> = s.iter().map(|x| geom::keyhole(x).iter().map(|p| [um(p.x), um(p.y)]).collect()).collect();
    if etch.iter().map(|p| p.len()).sum::<usize>() > chip_core::MAX_DRAWING_POINTS { return Err(format!("the shape has more than {} corners; simplify it first", chip_core::MAX_DRAWING_POINTS)); }
    let mut pins = vec![];
    for (dir, k, at) in [(180, 0, b[0]), (0, 0, b[2]), (270, 1, b[1]), (90, 1, b[3])] {
        // openings that reach this side of the drawing; narrow metal between two of them is a line
        let mut open: Vec<(i32, i32)> = s.iter().flatten().flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()]))).filter_map(|(p, q)| {
            let (pf, qf, pa, qa) = if k == 0 { (p.x, q.x, p.y, q.y) } else { (p.y, q.y, p.x, q.x) };
            (pf == at && qf == at && pa != qa).then_some((pa.min(qa), pa.max(qa)))
        }).collect();
        open.sort();
        for w in open.windows(2) {
            let (lo, hi) = (w[0].1, w[1].0);
            if (1..=100_000).contains(&(hi - lo)) && pins.len() < 8 {
                let m = um(lo + (hi - lo) / 2);
                pins.push(DrawingPin { p: format!("p{}", pins.len() + 1), x: if k == 0 { um(at) } else { m }, y: if k == 0 { m } else { um(at) }, dir });
            }
        }
    }
    Ok(Drawing { source: source.chars().take(200).collect(), etch, pins })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_problem;
    use chip_physics::field;
    fn comp(kind: Kind, p: &[(&str, f64)]) -> Component { Component { id: "X".into(), kind, x: 0.0, y: 0.0, rot: 0, shape: None, params: p.iter().map(|(k, v)| (k.to_string(), *v)).collect() } }

    /// Finger capacitors of Goeppl et al. 2008, table II: fingers 100 um long, 3.3 um wide and 3.3 um apart, simulated coupling
    /// capacitance; measured values agree with those within about 4 %. Their silicon carries 550 nm of oxide, which a cross-section
    /// calculation replaces by a uniform substrate of 6.6. The distance to the ground plane is not published (20 um here), so this
    /// is a check of size and trend only; docs/VALIDATION.md has the exact one.
    #[test]
    fn published_finger_capacitors() {
        let o = Options { cpw_width: 10.0, cpw_gap: 6.6, ..Default::default() };
        for (n, want) in [(1, 3.98), (2, 11.3), (4, 26.4), (6, 42.9), (8, 56.4)] {
            let c = comp(Kind::Capacitor, &[("fingers", 2.0 * n as f64), ("finger_length", 100.0), ("finger_width", 3.3), ("finger_gap", 3.3), ("ground_gap", 20.0)]);
            let f = field_problem(&c, &o, &Default::default()).unwrap();
            let r = field::capacitance(&f.conductors, &f.etch, f.frame, 6.6, None).unwrap();
            let got = -r.c[0][1] * 1e15;
            println!("{n}+{n}: {got:.2} fF, published {want}");
            assert!((got / want - 1.0).abs() < 0.13, "{n}+{n} fingers: {got:.2} fF, published {want}");
        }
    }
    #[test]
    fn slabs_keep_the_area() {
        let disc = area(&[arc(100.0, 0.0, 355.0)]);
        let r = slabs(&disc, &cuts(&[&disc], 6000));
        let a: f64 = r.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
        assert!((a / geom::shape_area_um2(&disc[0]) - 1.0).abs() < 3e-3);
    }
    #[test]
    fn drawing_of_a_line_with_a_pad() {
        // a pad 60 um square in an opening, with a 10 um line that leaves to the right through a 6 um gap on both sides
        let mm = |r: Rect| HERE.poly(&rect(r[0], r[1], r[2], r[3]));
        let metal = [mm([30.0, 30.0, 90.0, 90.0]), mm([90.0, 55.0, 200.0, 65.0])];
        let etch = geom::difference(&[mm([0.0, 0.0, 120.0, 120.0]), mm([120.0, 49.0, 200.0, 71.0])], &metal);
        let d = import(&geom::for_stream(&etch, 4000), false, "test").unwrap();
        assert_eq!(d.pins, vec![DrawingPin { p: "p1".into(), x: 100.0, y: 0.0, dir: 0 }]);
        let c = comp(Kind::Shape, &[]);
        let (cell, groups) = drawing(&c, &d, &Default::default()).unwrap();
        let f = cell.field.unwrap();
        assert!(groups.is_empty() && f.names == ["p1"] && f.conductors.len() == 1);
        let r = field::capacitance(&f.conductors, &f.etch, f.frame, 11.9, None).unwrap();
        // the same as rectangles, without the detour over a drawing
        let q = field::capacitance(&[vec![[-70.0, -30.0, -10.0, 30.0], [-10.0, -5.0, 100.0, 5.0]]], &[[-100.0, -60.0, 20.0, 60.0], [20.0, -11.0, 106.0, 11.0]], [-210.0, -170.0, 216.0, 170.0], 11.9, None).unwrap();
        assert!((r.c[0][0] / q.c[0][0] - 1.0).abs() < 0.01, "{:e} {:e}", r.c[0][0], q.c[0][0]);
        // the metal of the same mask gives the same drawing
        let ground = geom::difference(&[mm([-50.0, -50.0, 200.0, 170.0])], &geom::for_stream(&etch, 4000));
        let e = import(&geom::for_stream(&ground, 4000), true, "test").unwrap();
        assert_eq!(e.pins, d.pins);
        assert!(import(&[], false, "").is_err() && import(&[mm([0.0, 0.0, 50.0, 50.0])], true, "").is_err());
    }
}
