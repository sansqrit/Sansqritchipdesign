//! Design rule, connectivity and electrical rule checks. They look only at finished polygons, so they also catch
//! mistakes made by the layout generator.
use chip_core::{Design, Kind, Pdk, Purpose};
use chip_layout::geom::{self, Contour, Rule, Shape, P};
use chip_layout::{Issue, Layout, Role};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub rule: String,
    pub what: String,
    pub limit: String,
    pub count: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub issues: Vec<Issue>,
    pub checks: Vec<Check>,
    pub errors: usize,
    pub warnings: usize,
    pub nets: usize,
    pub islands: usize,
    pub junctions: usize,
    pub crossovers: usize,
    pub ground_bridges: usize,
    pub etched_fraction: f64,
}

struct Edge {
    a: P,
    b: P,
}
fn edges(shapes: &[Shape]) -> Vec<Edge> {
    let mut out = vec![];
    for s in shapes {
        for (i, c) in s.iter().enumerate() {
            // interior on the left: outline counter-clockwise, holes clockwise
            let fwd = (geom::area2(c) > 0) == (i == 0);
            for k in 0..c.len() {
                let (p, q) = (c[k], c[(k + 1) % c.len()]);
                out.push(if fwd { Edge { a: p, b: q } } else { Edge { a: q, b: p } });
            }
        }
    }
    out
}

/// Facing edge pairs closer than `limit` nm, measured where they overlap in projection.
/// `inside` = true measures the width of the shapes, false measures the space between them.
pub fn facing(shapes: &[Shape], limit: f64, inside: bool) -> Vec<(f64, [f64; 2])> {
    let e = edges(shapes);
    let size = (limit * 2.0).max(4000.0) as i64;
    let mut grid: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    let cells = |x: &Edge, grow: f64| -> BTreeSet<(i64, i64)> {
        let (ax, ay, bx, by) = (x.a.x as f64, x.a.y as f64, x.b.x as f64, x.b.y as f64);
        let n = ((bx - ax).hypot(by - ay) / (size as f64 / 2.0)).ceil().max(1.0) as i64;
        let mut s = BTreeSet::new();
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let (px, py) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            for dx in [-grow, 0.0, grow] {
                for dy in [-grow, 0.0, grow] {
                    s.insert((((px + dx) / size as f64).floor() as i64, ((py + dy) / size as f64).floor() as i64));
                }
            }
        }
        s
    };
    for (i, x) in e.iter().enumerate() {
        for c in cells(x, 0.0) {
            grid.entry(c).or_default().push(i as u32);
        }
    }
    let side = if inside { 1.0 } else { -1.0 };
    let mut hits: Vec<(f64, [f64; 2])> = e.par_iter().enumerate().flat_map_iter(|(i, x)| {
        let (ax, ay) = (x.a.x as f64, x.a.y as f64);
        let (ux, uy) = (x.b.x as f64 - ax, x.b.y as f64 - ay);
        let l = ux.hypot(uy);
        let (ux, uy) = (ux / l, uy / l);
        let near: BTreeSet<u32> = cells(x, limit).iter().filter_map(|c| grid.get(c)).flatten().copied().filter(|j| *j as usize > i).collect();
        let e = &e;
        near.into_iter().filter_map(move |j| {
            let y = &e[j as usize];
            let loc = |p: P| { let (dx, dy) = (p.x as f64 - ax, p.y as f64 - ay); (dx * ux + dy * uy, side * (ux * dy - uy * dx)) };
            let (p, q) = (loc(y.a), loc(y.b));
            // must run the other way (within 60 degrees) and lie on the measured side
            let (dt, dn) = (q.0 - p.0, q.1 - p.1);
            if dt >= -0.5 * dt.hypot(dn) {
                return None;
            }
            let (t0, t1) = (q.0.max(0.0), p.0.min(l));
            if t1 - t0 <= 1.0 {
                return None;
            }
            let h = |t: f64| p.1 + (t - p.0) / dt * dn;
            let (h0, h1) = (h(t0), h(t1));
            let m = h0.min(h1);
            // tolerance: arcs are polygons, whose facing chords are up to 4 nm closer than the drawn width
            if m <= 0.5 || m >= limit - (0.1 * limit).min(6.0) {
                return None;
            }
            let t = if h0 < h1 { t0 } else { t1 };
            Some((m, [(ax + ux * t) / 1000.0, (ay + uy * t) / 1000.0]))
        })
    }).collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, [f64; 2])> = vec![];
    for h in hits {
        if out.len() < 500 && !out.iter().any(|o| (o.1[0] - h.1[0]).abs() + (o.1[1] - h.1[1]).abs() < 30.0) {
            out.push(h);
        }
    }
    out
}

fn box_um(b: geom::BBox) -> [f64; 2] {
    [(b[0] as f64 + b[2] as f64) / 2000.0, (b[1] as f64 + b[3] as f64) / 2000.0]
}

pub fn verify(d: &Design, pdk: &Pdk, l: &Layout) -> Report {
    let t0 = std::time::Instant::now();
    let mut issues = l.issues.clone();
    let mut checks = vec![];
    let r = &pdk.rules;
    let mut run = |issues: &mut Vec<Issue>, rule: &str, what: &str, limit: String, found: Vec<Issue>| {
        checks.push(Check { rule: rule.into(), what: what.into(), limit, count: found.len() });
        issues.extend(found);
    };
    let e = |rule: &str, m: String, at: [f64; 2]| Issue::new(rule, "error", m, Some(at), &[]);

    let ((width, space), (die_ok, edge)) = rayon::join(
        || rayon::join(|| facing(&l.etch, r.min_etch_width * 1000.0, true), || facing(&l.etch, r.min_metal_width * 1000.0, false)),
        || {
            let die = (d.die.width <= r.max_die_width && d.die.height <= r.max_die_height) || (d.die.height <= r.max_die_width && d.die.width <= r.max_die_height);
            let c = (r.edge_clearance * 1000.0) as i32;
            let lim = [l.die[0] + c, l.die[1] + c, l.die[2] - c, l.die[3] - c];
            let all = l.etch.iter().map(|s| &s[0]).chain(l.extra.iter().map(|x| &x.1)).chain(l.bridges.iter().map(|b| &b.span));
            let mut bad: Vec<[f64; 2]> = vec![];
            for x in all {
                for p in x {
                    let q = [p.x as f64 / 1000.0, p.y as f64 / 1000.0];
                    if (p.x < lim[0] || p.y < lim[1] || p.x > lim[2] || p.y > lim[3]) && !bad.iter().any(|b| (b[0] - q[0]).hypot(b[1] - q[1]) < 400.0) {
                        bad.push(q);
                    }
                }
            }
            (die, bad)
        },
    );
    run(&mut issues, "M1.GAP", "Smallest etched gap in the base metal", format!(">= {} um", r.min_etch_width),
        width.into_iter().map(|(w, at)| e("M1.GAP", format!("gap is {:.3} um", w / 1000.0), at)).collect());
    run(&mut issues, "M1.WIDTH", "Smallest metal width, including ground between lines", format!(">= {} um", r.min_metal_width),
        space.into_iter().map(|(w, at)| e("M1.WIDTH", format!("metal is {:.3} um wide", w / 1000.0), at)).collect());
    run(&mut issues, "DIE.EDGE", "Distance from any feature to the die edge", format!(">= {} um", r.edge_clearance),
        edge.into_iter().map(|at| e("DIE.EDGE", "feature is too close to the die edge, or outside the die".into(), at)).collect());
    run(&mut issues, "DIE.SIZE", "Die fits the exposure field", format!("<= {} x {} um", r.max_die_width, r.max_die_height),
        if die_ok { vec![] } else { vec![e("DIE.SIZE", format!("die is {} x {} um", d.die.width, d.die.height), [d.die.width / 2.0, d.die.height / 2.0])] });
    run(&mut issues, "JJ.WIDTH", "Junction finger width", format!(">= {} um", r.min_jj_width),
        l.junctions.iter().filter(|j| j.side_um < r.min_jj_width).map(|j| Issue::new("JJ.WIDTH", "error", format!("{}: junction finger is {:.0} nm", j.component, j.side_um * 1000.0), Some(j.at), &[&j.component])).collect());

    // contacts: both electrodes must cover the base metal they land on
    let by = |p: Purpose| -> Vec<Contour> { l.extra.iter().filter(|x| x.0 == p).map(|x| x.1.clone()).collect() };
    let (jb, jt) = (by(Purpose::JjBottom), by(Purpose::JjTop));
    let half = (r.jj_contact_overlap * 500.0) as i32;
    let probe_box = |p: P| vec![P::new(p.x - half, p.y - half), P::new(p.x + half, p.y - half), P::new(p.x + half, p.y + half), P::new(p.x - half, p.y + half)];
    // one boolean pass for all boxes together: which of them stick out of `layer`, or touch the etch?
    let marked = |boxes: &[Contour], left: Vec<Shape>| -> Vec<bool> {
        let hits: Vec<geom::BBox> = left.iter().map(|s| geom::bbox(s[0].iter())).collect();
        boxes.iter().map(|c| { let b = geom::bbox(c.iter()); hits.iter().any(|h| h[0] >= b[0] && h[1] >= b[1] && h[2] <= b[2] && h[3] <= b[3]) }).collect()
    };
    let on_etch = |boxes: &[Contour]| -> Vec<bool> {
        let s: Vec<Shape> = boxes.iter().map(|c| vec![c.clone()]).collect();
        marked(boxes, if s.is_empty() { vec![] } else { geom::shapes_op(&s, &l.etch, Rule::Intersect) })
    };
    let ends_a: Vec<Contour> = l.junctions.iter().map(|j| probe_box(j.probes[0])).collect();
    let ends_b: Vec<Contour> = l.junctions.iter().map(|j| probe_box(j.probes[1])).collect();
    let bad_jj: Vec<bool> = [marked(&ends_a, geom::difference(&ends_a, &jb)), marked(&ends_b, geom::difference(&ends_b, &jt)), on_etch(&ends_a), on_etch(&ends_b)]
        .into_iter().fold(vec![false; l.junctions.len()], |acc, v| acc.iter().zip(&v).map(|(x, y)| *x || *y).collect());
    run(&mut issues, "JJ.CONTACT", "Junction electrodes overlap the base metal", format!(">= {} um square", r.jj_contact_overlap),
        l.junctions.iter().zip(&bad_jj).filter(|x| *x.1)
            .map(|(j, _)| Issue::new("JJ.CONTACT", "error", format!("{}: a junction lead does not land on metal", j.component), Some(j.at), &[&j.component])).collect());
    let feet: Vec<Contour> = l.bridges.iter().flat_map(|b| b.pads.iter().cloned()).collect();
    let wet = on_etch(&feet);
    let air: Vec<_> = l.bridges.iter().zip(wet.chunks(2)).filter(|(b, _)| !b.flip).collect();
    run(&mut issues, "AB.SPAN", "Airbridge span", format!("{} to {} um", r.bridge_span_min, r.bridge_span_max),
        air.iter().map(|x| x.0).filter(|b| b.span_um < r.bridge_span_min || b.span_um > r.bridge_span_max).map(|b| e("AB.SPAN", format!("bridge spans {:.1} um", b.span_um), b.at)).collect());
    let small = |c: &Contour| { let b = geom::bbox(c.iter()); ((b[2] - b[0]).min(b[3] - b[1]) as f64) < r.bridge_pad_min * 1000.0 };
    run(&mut issues, "AB.PAD", "Airbridge pad size and landing", format!(">= {} um, on metal", r.bridge_pad_min),
        air.iter().filter(|(b, w)| w[0] || w[1] || b.pads.iter().any(small)).map(|(b, _)| e("AB.PAD", "bridge pad is too small or not fully on metal".into(), b.at)).collect());
    if l.cap.is_some() {
        let feet = by(Purpose::FlipBump);
        let (here, above) = (on_etch(&feet), { let s: Vec<Shape> = feet.iter().map(|c| vec![c.clone()]).collect(); marked(&feet, geom::shapes_op(&s, &geom::union(&by(Purpose::CapEtch)), Rule::Intersect)) });
        run(&mut issues, "FLIP.LAND", "Indium bumps stand on metal of both chips", "on metal".into(),
            feet.iter().zip(here.iter().zip(&above)).filter(|(_, (a, b))| **a || **b).map(|(c, _)| e("FLIP.LAND", "an indium bump does not stand on metal of both chips".into(), box_um(geom::bbox(c.iter())))).collect());
    }
    let mut runs = vec![];
    if d.options.ground_bridges {
        for w in &l.wires {
            let (mut s, mut last, mut worst, mut at) = (0.0, 0.0, 0.0f64, w.points[0]);
            for p in w.points.windows(2) {
                let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
                let len = dx.hypot(dy);
                let mut on: Vec<f64> = l.bridges.iter().filter_map(|b| {
                    let (qx, qy) = (b.at[0] - p[0][0], b.at[1] - p[0][1]);
                    let (t, n) = ((qx * dx + qy * dy) / len, (qx * dy - qy * dx) / len);
                    (n.abs() < 1.0 && t >= 0.0 && t <= len).then_some(t)
                }).collect();
                on.sort_by(f64::total_cmp);
                for t in on {
                    if s + t - last > worst { worst = s + t - last; at = [p[0][0] + dx * t / len, p[0][1] + dy * t / len]; }
                    last = s + t;
                }
                s += len;
            }
            worst = worst.max(s - last);
            if worst > r.max_unbridged_cpw {
                runs.push(Issue::new("AB.PITCH", "warning", format!("{}: {:.0} um without a ground bridge can carry slot modes", w.id, worst), Some(at), &[&w.id]));
            }
        }
    }
    run(&mut issues, "AB.PITCH", "Longest line without a ground bridge", format!("<= {} um", r.max_unbridged_cpw), runs);

    // ── layers of the other technologies ──
    for y in pdk.layers.iter().filter(|y| Purpose::OPTIONAL.contains(&y.purpose)) {
        let c = by(y.purpose);
        if c.is_empty() { continue; }
        let s = geom::union(&c);
        for (limit, inside, what) in [(y.min_width, true, "width"), (y.min_space, false, "space")] {
            let Some(m) = limit else { continue };
            let rule = format!("{}.{}", y.name, what.to_uppercase());
            let mut found: Vec<Issue> = facing(&s, m * 1000.0, inside).into_iter().map(|(w, at)| e(&rule, format!("{} {what} is {:.0} nm; the process needs {:.0} nm", y.name, w, m * 1000.0), at)).collect();
            found.extend(wedges(&s, inside).into_iter().map(|(a, at)| e(&rule, format!("{}: two edges meet at {a:.0} degrees, so the {what} shrinks to nothing", y.name), at)));
            run(&mut issues, &rule, &format!("Smallest {what} on layer {}", y.name), format!(">= {m} um"), found);
        }
    }
    if d.components.iter().any(|c| c.kind.modality() != "superconducting" && c.kind.modality() != "support") {
        run(&mut issues, "ENV", "Every component can work at the chosen temperature and field", "compatible".into(), conditions(d, pdk));
    }

    let t1 = std::time::Instant::now();
    // ── connectivity from polygons ──
    let die = vec![vec![P::new(l.die[0], l.die[1]), P::new(l.die[2], l.die[1]), P::new(l.die[2], l.die[3]), P::new(l.die[0], l.die[3])]];
    let mut removed = l.etch.clone();
    removed.extend(by(Purpose::LvsCut).into_iter().map(|c| vec![c]));
    let islands = geom::shapes_op(&[die], &removed, Rule::Difference);
    let boxes: Vec<geom::BBox> = islands.iter().map(|s| geom::bbox(s[0].iter())).collect();
    let ground = (0..islands.len()).max_by(|&a, &b| geom::shape_area_um2(&islands[a]).total_cmp(&geom::shape_area_um2(&islands[b]))).unwrap_or(0);
    let locate = |p: P| -> Option<usize> {
        let q = [p.x, p.y, p.x, p.y];
        (0..islands.len()).filter(|&i| i != ground && geom::overlaps(&boxes[i], &q)).find(|&i| geom::contains(&islands[i], p))
            .or_else(|| islands.get(ground).is_some_and(|g| geom::contains(g, p)).then_some(ground))
    };
    let mut up: Vec<usize> = (0..islands.len()).collect();
    fn root(up: &[usize], mut i: usize) -> usize { while up[i] != i { i = up[i]; } i }
    let mut lvs = vec![];
    let signal: BTreeSet<usize> = l.probes.iter().filter_map(|x| locate(x.1)).filter(|&i| i != ground).collect();
    for b in &l.bridges {
        match (locate(b.probes[0]), locate(b.probes[1])) {
            // ground bridges tie together ground patches that the wiring has separated
            (Some(x), Some(y)) if b.signal || !(signal.contains(&x) || signal.contains(&y)) => { let (x, y) = (root(&up, x), root(&up, y)); up[x.max(y)] = x.min(y); }
            _ => lvs.push(e("LVS.BRIDGE", "a bridge foot does not land where it should".into(), b.at)),
        }
    }
    // a ground bump ties the metal it stands on to the ground of the facing chip, and through it to all other ground
    for c in l.cap.iter().flat_map(|_| by(Purpose::FlipBump)) {
        let b = geom::bbox(c.iter());
        if let Some(i) = locate(P::new((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)).filter(|i| !signal.contains(i)) { let (x, y) = (root(&up, i), root(&up, ground)); up[x.max(y)] = x.min(y); }
    }
    let ground_root = root(&up, ground);
    let mut net_at: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    let mut owner: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    let mut place: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
    for (net, p) in &l.probes {
        let at = [p.x as f64 / 1000.0, p.y as f64 / 1000.0];
        place.entry(net).or_insert(at);
        match locate(*p) {
            Some(i) => {
                net_at.entry(net).or_default().insert(root(&up, i));
                owner.entry(root(&up, i)).or_default().insert(net);
            }
            None => lvs.push(e("LVS.MISSING", format!("net {net} has no metal at an expected point"), at)),
        }
    }
    let ends = |net: &str| -> String {
        let w: Vec<&str> = l.wires.iter().filter(|w| [&w.a, &w.b].iter().any(|p| format!("{}.{}", p.c, p.p) == net)).map(|w| w.id.as_str()).collect();
        if w.is_empty() { net.to_string() } else { format!("{net} ({})", w.join(", ")) }
    };
    for (net, s) in &net_at {
        if s.len() > 1 {
            lvs.push(e("LVS.OPEN", format!("{} is broken into {} pieces", ends(net), s.len()), place[net]));
        }
        if s.contains(&ground_root) {
            lvs.push(e("LVS.SHORT", format!("{} is shorted to ground", ends(net)), place[net]));
        }
    }
    for (i, n) in &owner {
        if *i != ground_root && n.len() > 1 {
            let v: Vec<String> = n.iter().map(|x| ends(x)).collect();
            lvs.push(e("LVS.SHORT", format!("{} are shorted together", v.join(" and ")), place[n.iter().next().unwrap()]));
        }
    }
    for j in &l.junctions {
        for (p, net) in j.probes.iter().zip(&j.nets) {
            let i = locate(*p).map(|i| root(&up, i));
            let ok = if net.is_empty() { i == Some(ground_root) } else { i.is_some() && net_at.get(net.as_str()).and_then(|s| s.first().copied()) == i };
            if !ok {
                lvs.push(Issue::new("LVS.JUNCTION", "error", format!("{}: a junction connects to the wrong metal", j.component), Some(j.at), &[&j.component]));
            }
        }
    }
    for i in 0..islands.len() {
        if root(&up, i) != ground_root && !owner.contains_key(&root(&up, i)) {
            lvs.push(e("LVS.FLOATING", "metal that belongs to no net is cut off from ground".into(), box_um(boxes[i])));
        }
    }
    run(&mut issues, "LVS", "Connections in the drawn metal match the schematic", "exact".into(), lvs);

    if std::env::var("CHIP_TIMING").is_ok() { eprintln!("verify: rules {:?}, connectivity {:?}", t1 - t0, t1.elapsed()); }
    // ── schematic completeness ──
    let mut erc = vec![];
    let wired = |c: &str, p: &str| d.wires.iter().any(|w| [&w.a, &w.b].iter().any(|x| x.c == c && x.p == p));
    for c in &d.components {
        let mut need = |p: &str, why: &str| {
            if !wired(&c.id, p) {
                erc.push(Issue::new("ERC.OPEN", "warning", format!("{}: {why}", c.id), Some([c.x, c.y]), &[&c.id]));
            }
        };
        match c.kind {
            Kind::Xmon | Kind::Pocket | Kind::Concentric => {
                need("ro", "no readout resonator is connected");
                need("drive", "no drive line is connected");
                if c.kind == Kind::Xmon && chip_layout::cells::param(c, "tunable") >= 0.5 {
                    need("flux", "tunable, but no flux line is connected");
                }
            }
            Kind::Coupler => need("flux", "no flux line is connected, so the coupling cannot be switched"),
            Kind::Fluxonium | Kind::CatQubit | Kind::SpinArray | Kind::Donor => { need("ro", "no readout is connected"); need("drive", "no drive line is connected"); }
            Kind::Tetron | Kind::Snspd => need("ro", "no readout is connected"),
            Kind::IonTrap => need("rf", "no RF supply is connected"),
            Kind::ColorCenter => need("drive", "no drive line is connected"),
            Kind::PhotonSource => { need("bias", "no bias line is connected"); need("opt", "its light goes nowhere"); }
            Kind::PairSource | Kind::Grating | Kind::Transducer => need("opt", "its light path is open"),
            Kind::PulseDriver => need("bus", "no processor is connected"),
            Kind::Digitizer => need("in", "no signal is connected"),
            Kind::Capacitor => { need("a", "side A is open"); need("b", "side B is open"); }
            Kind::Feedline => { need("a", "end A is open"); need("b", "end B is open"); }
            Kind::Launchpad | Kind::Bump => need("c", "pad is not connected"),
            _ => {}
        }
    }
    for w in &l.wires {
        if w.role == Role::Drive || w.role == Role::Flux {
            let pad = [&w.a, &w.b].iter().any(|p| d.component(&p.c).is_some_and(|c| matches!(c.kind, Kind::Launchpad | Kind::Bump) || c.kind.is_control()));
            if !pad {
                erc.push(Issue::new("ERC.PAD", "error", format!("{}: a control line must end on a launch pad, a bump or a control chiplet", w.id), Some(w.points[0]), &[&w.id]));
            }
        }
    }
    run(&mut issues, "ERC", "Every qubit is readable and controllable, no open ends", "complete".into(), erc);
    for i in &l.issues {
        match checks.iter_mut().find(|c| c.rule == i.rule) {
            Some(c) => c.count += 1,
            None => checks.push(Check { rule: i.rule.clone(), what: "Reported while building the layout".into(), limit: String::new(), count: 1 }),
        }
    }
    let area: f64 = l.etch.iter().map(geom::shape_area_um2).sum();
    issues.sort_by_key(|i| i.severity != "error");
    Report {
        errors: issues.iter().filter(|i| i.severity == "error").count(),
        warnings: issues.iter().filter(|i| i.severity != "error").count(),
        issues,
        checks,
        nets: net_at.len(),
        islands: islands.len().saturating_sub(1),
        junctions: l.junctions.len(),
        crossovers: l.bridges.iter().filter(|b| b.signal).count(),
        ground_bridges: l.bridges.iter().filter(|b| !b.signal).count(),
        etched_fraction: area / (d.die.width * d.die.height),
    }
}

/// Temperature, field and light conflicts between components on one die.
fn conditions(d: &Design, pdk: &Pdk) -> Vec<Issue> {
    use chip_layout::blocks::environment;
    let (t, b) = (d.operating.stage_temperature_k, d.operating.magnetic_field_t);
    let mut out = vec![];
    let mut seen: BTreeSet<(String, u8)> = BTreeSet::new();
    let env: Vec<_> = d.components.iter().map(|c| (c, environment(c.kind, pdk.stack.metal_tc_k))).collect();
    let mut say = |c: &chip_core::Component, k: u8, text: String| {
        // one message per kind of component keeps large arrays readable
        if seen.insert((format!("{:?}", c.kind), k)) { out.push(Issue::new("ENV", "warning", format!("{}: {text}", c.id), Some([c.x, c.y]), &[&c.id])); }
    };
    for (c, e) in &env {
        if t > e.max_temperature_k { say(c, 0, format!("works up to about {} K, but the plate is at {t} K", e.max_temperature_k)); }
        if b < e.min_field_t { say(c, 1, format!("needs a magnetic field of at least {} T; the design has {b} T", e.min_field_t)); }
        if b > e.max_field_t { say(c, 2, format!("stops working above about {} T; the design has {b} T", e.max_field_t)); }
        if e.light && matches!(c.kind, Kind::IonTrap | Kind::AtomArray | Kind::ColorCenter | Kind::PairSource | Kind::Transducer) {
            let near = env.iter().filter(|(o, _)| o.kind.is_qubit() || matches!(o.kind, Kind::Fluxonium | Kind::CatQubit | Kind::Coupler | Kind::Tetron)).map(|(o, _)| (o.x - c.x).hypot(o.y - c.y)).fold(f64::MAX, f64::min);
            if near < 2000.0 { say(c, 3, format!("its laser light can break Cooper pairs in a superconducting qubit only {near:.0} um away. Keep 2 mm or more, or add a light shield")); }
        }
    }
    out
}

/// Corners sharper than 30 degrees: spikes of the shape itself (`inside`) or cracks in it. Edges below 25 nm are rounding.
fn wedges(s: &[geom::Shape], inside: bool) -> Vec<(f64, [f64; 2])> {
    let mut out = vec![];
    for c in s.iter().flatten() {
        let n = c.len();
        for i in 0..n {
            let (a, p, b) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
            let (u, v) = ([(a.x - p.x) as f64, (a.y - p.y) as f64], [(b.x - p.x) as f64, (b.y - p.y) as f64]);
            if u[0].hypot(u[1]) < 25.0 || v[0].hypot(v[1]) < 25.0 { continue; }
            // outlines run with the material on their left
            let cross = v[0] * u[1] - v[1] * u[0];
            let angle = cross.abs().atan2(u[0] * v[0] + u[1] * v[1]).to_degrees();
            if angle < 30.0 && (cross > 0.0) == inside { out.push((angle, [p.x as f64 / 1000.0, p.y as f64 / 1000.0])); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sq(x: i32, y: i32, w: i32, h: i32) -> Contour {
        vec![P::new(x, y), P::new(x + w, y), P::new(x + w, y + h), P::new(x, y + h)]
    }
    #[test]
    fn sharp_corners() {
        // a square with a narrow crack cut into its right side, then the crack's own shape as a spike
        let crack = vec![P::new(10_000, 4_900), P::new(10_000, 5_100), P::new(5_000, 5_000)];
        let cracked = geom::shapes_op(&[vec![sq(0, 0, 10_000, 10_000)]], &[vec![crack.clone()]], Rule::Difference);
        assert_eq!((wedges(&cracked, true).len(), wedges(&cracked, false).len()), (0, 1));
        assert_eq!(wedges(&cracked, false)[0].1, [5.0, 5.0]);
        let spike = geom::union(&[crack]);
        assert_eq!((wedges(&spike, true).len(), wedges(&spike, false).len()), (1, 0));
        // the same crack as a closed hole
        let hole = vec![P::new(9_000, 4_900), P::new(9_000, 5_100), P::new(4_000, 5_000)];
        let holed = geom::shapes_op(&[vec![sq(0, 0, 10_000, 10_000)]], &[vec![hole]], Rule::Difference);
        assert_eq!((wedges(&holed, true).len(), wedges(&holed, false).len()), (0, 1));
        assert!(wedges(&geom::union(&[sq(0, 0, 9000, 9000)]), true).is_empty());
    }
    #[test]
    fn width_and_space() {
        let s = geom::union(&[sq(0, 0, 2_500, 50_000), sq(5_500, 0, 10_000, 50_000)]);
        let w = facing(&s, 3000.0, true);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].0, 2500.0);
        let g = facing(&s, 4000.0, false);
        assert_eq!((g.len(), g[0].0), (1, 3000.0));
        assert!(facing(&s, 2500.0, true).is_empty() && facing(&s, 3000.0, false).is_empty());
        // corner to corner steps do not count as facing
        assert!(facing(&geom::union(&[sq(0, 0, 9000, 9000), sq(20_000, 20_000, 9000, 9000)]), 3000.0, false).is_empty());
    }
}
