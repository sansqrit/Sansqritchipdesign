use chip_core::*;
use chip_engine::templates::*;
use chip_layout::elaborate;
use chip_verify::verify;

fn clean(kind: Lattice, n: usize, tunable: bool) {
    let (d, p) = (lattice("t", "T", kind, n, tunable).unwrap(), Pdk::demo());
    let l = elaborate(&d, &p).unwrap();
    let r = verify(&d, &p, &l);
    assert_eq!((r.errors, r.warnings), (0, 0), "{kind:?} {n}: {:#?}", r.issues.iter().take(5).collect::<Vec<_>>());
    assert_eq!(l.qubits.len(), n);
    let a = chip_engine::analyze(&d, &p, &l);
    assert!(a.collisions.is_empty() && a.couplings.len() == l.wires.iter().filter(|w| w.role == chip_layout::Role::Coupler).count());
}
#[test] fn chains() { clean(Lattice::Chain, 1, false); clean(Lattice::Chain, 5, true); clean(Lattice::Chain, 17, false); }
#[test] fn grid() { clean(Lattice::Grid, 12, true); }
#[test] fn heavy() { clean(Lattice::HeavyHex, 23, false); clean(Lattice::HeavySquare, 13, false); }

/// Break a clean chip in one way at a time; the matching rule must fire.
#[test]
fn seeded_defects_are_found() {
    let (d, p) = (lattice("t", "T", Lattice::Chain, 2, true).unwrap(), Pdk::demo());
    let good = || elaborate(&d, &p).unwrap();
    let fires = |rule: &str, l: &chip_layout::Layout, d: &Design, p: &Pdk| {
        let r = verify(d, p, l);
        assert!(r.issues.iter().any(|i| i.rule == rule), "{rule} not reported, got {:?}", r.issues.iter().map(|i| &i.rule).collect::<Vec<_>>());
    };
    use chip_layout::geom::{self, Rule, P};
    let sq = |x: f64, y: f64, w: f64, h: f64| vec![vec![geom::pt(x, y), geom::pt(x + w, y), geom::pt(x + w, y + h), geom::pt(x, y + h)]];
    let q1 = d.component("Q1").unwrap();
    let drive = good().wires.iter().find(|w| w.id == "wD1").unwrap().points.clone();
    let on = [(drive[0][0] + drive[1][0]) / 2.0, (drive[0][1] + drive[1][1]) / 2.0];
    // cut a wire
    let mut l = good();
    l.etch = geom::shapes_op(&l.etch, &[sq(on[0] - 20.0, on[1] - 5.0, 40.0, 10.0)], Rule::Union);
    fires("LVS.OPEN", &l, &d, &p);
    // metal across a gap shorts the wire to ground
    let mut l = good();
    l.etch = geom::shapes_op(&l.etch, &[sq(on[0], on[1] - 5.0, 40.0, 10.0)], Rule::Difference);
    fires("LVS.SHORT", &l, &d, &p);
    // a sliver of ground between two etched areas
    let mut l = good();
    l.etch = geom::shapes_op(&l.etch, &[sq(on[0] + 13.0, on[1] - 10.0, 10.0, 20.0)], Rule::Union);
    fires("M1.WIDTH", &l, &d, &p);
    let mut l = good();
    l.etch.push(sq(700.0, 2200.0, 2.0, 50.0));
    fires("M1.GAP", &l, &d, &p);
    let mut l = good();
    l.etch.push(sq(100.0, 1500.0, 20.0, 20.0));
    fires("DIE.EDGE", &l, &d, &p);
    // junction electrode missing its landing, junction in the wrong place, floating metal
    let mut l = good();
    l.extra.retain(|x| x.0 != Purpose::JjTop);
    fires("JJ.CONTACT", &l, &d, &p);
    let mut l = good();
    l.junctions[0].probes[1] = P::new(geom::nm(q1.x), geom::nm(q1.y));
    fires("LVS.JUNCTION", &l, &d, &p);
    let mut l = good();
    l.etch.extend(geom::shapes_op(&[sq(700.0, 2200.0, 60.0, 60.0)], &[sq(715.0, 2215.0, 30.0, 30.0)], Rule::Difference));
    fires("LVS.FLOATING", &l, &d, &p);
    let mut l = good();
    l.bridges[0].span_um = 120.0;
    fires("AB.SPAN", &l, &d, &p);
    // process limits
    let with = |f: &dyn Fn(&mut Rules)| { let mut q = p.clone(); f(&mut q.rules); q };
    fires("JJ.WIDTH", &good(), &d, &with(&|r| r.min_jj_width = 0.2));
    fires("DIE.SIZE", &good(), &d, &with(&|r| { r.max_die_width = 3000.0; r.max_die_height = 3500.0 }));
    fires("AB.PITCH", &good(), &d, &with(&|r| r.max_unbridged_cpw = 100.0));
    // schematic mistakes
    let mut e = d.clone();
    e.wires.retain(|w| w.id != "wD1");
    fires("ERC.OPEN", &elaborate(&e, &p).unwrap(), &e, &p);
    let mut e = d.clone();
    let x = e.component("Q1").unwrap().x;
    e.components.iter_mut().find(|c| c.id == "Q2").unwrap().x = x + 200.0;
    fires("OVERLAP", &elaborate(&e, &p).unwrap(), &e, &p);
    let mut e = d.clone();
    e.components.iter_mut().find(|c| c.id == "R1").unwrap().y -= 100.0;
    fires("RES.FEEDLINE", &elaborate(&e, &p).unwrap(), &e, &p);
}

/// The other qubit shape, hand-placed and rotated, with an automatically routed coupler.
#[test]
fn pocket_transmons() {
    let p = Pdk::demo();
    let mut d = Design::blank("pocket", "Pocket", 6000.0, 5000.0);
    let c = |id: &str, kind, x, y, rot, q: &[(&str, f64)]| Component { id: id.into(), kind, x, y, rot, shape: None, params: q.iter().map(|(k, v)| (k.to_string(), *v)).collect() };
    let w = |id: &str, a: (&str, &str), b: (&str, &str)| Wire { id: id.into(), a: PinRef { c: a.0.into(), p: a.1.into() }, b: PinRef { c: b.0.into(), p: b.1.into() }, path: vec![] };
    d.components = vec![
        c("QA", Kind::Pocket, 2000.0, 2000.0, 0, &[("f01_ghz", 4.9)]), c("QB", Kind::Pocket, 4000.0, 2000.0, 0, &[("f01_ghz", 5.0)]),
        c("F", Kind::Feedline, 3000.0, 3400.0, 0, &[("length", 3600.0)]), c("RA", Kind::Resonator, 2300.0, 3373.0, 0, &[("f_ghz", 6.9)]), c("RB", Kind::Resonator, 4300.0, 3373.0, 0, &[("f_ghz", 7.1)]),
        c("L1", Kind::Launchpad, 500.0, 3400.0, 0, &[]), c("L2", Kind::Launchpad, 5500.0, 3400.0, 180, &[]), c("L3", Kind::Launchpad, 500.0, 2000.0, 0, &[]), c("L4", Kind::Launchpad, 5500.0, 1000.0, 180, &[]),
        c("T1", Kind::JjTest, 3000.0, 700.0, 90, &[]),
    ];
    d.wires = vec![w("w1", ("QA", "ro"), ("RA", "q")), w("w2", ("QB", "ro"), ("RB", "q")), w("w3", ("F", "a"), ("L1", "c")), w("w4", ("F", "b"), ("L2", "c")), w("w5", ("QA", "se"), ("QB", "sw")), w("w6", ("QA", "drive"), ("L3", "c")), w("w7", ("QB", "drive"), ("L4", "c"))];
    let l = elaborate(&d, &p).unwrap();
    let r = verify(&d, &p, &l);
    assert_eq!(r.errors, 0, "{:#?}", r.issues);
    let a = chip_engine::analyze(&d, &p, &l);
    assert!((a.qubits[0].f01_hz / 4.9e9 - 1.0).abs() < 1e-6 && a.qubits[0].alpha_hz < -100e6, "{:?}", a.qubits[0]);
    assert!(a.couplings[0].j_hz > 1e5 && a.qubits[0].readout.is_some());
}
/// Parts that are placed but not wired yet are unfinished, not short-circuited, whichever way they point.
#[test]
fn loose_parts_are_only_open() {
    let p = Pdk::demo();
    for rot in [0, 90, 180, 270] {
        let mut d = Design::blank("t", "T", 9000.0, 9000.0);
        for (i, kind) in [Kind::Xmon, Kind::Pocket, Kind::Resonator, Kind::Feedline, Kind::Launchpad, Kind::Bump, Kind::JjTest, Kind::Mark].into_iter().enumerate() {
            let (x, y) = (1500.0 + 2000.0 * (i % 4) as f64, 3000.0 + 3000.0 * (i / 4) as f64);
            d.components.push(Component { id: format!("X{i}"), kind, x, y, rot, shape: None, params: Default::default() });
        }
        let r = verify(&d, &p, &elaborate(&d, &p).unwrap());
        let e: Vec<_> = r.issues.iter().filter(|i| i.severity == "error").map(|i| &i.rule).collect();
        assert_eq!(e, ["RES.FEEDLINE"], "{rot}: {:#?}", r.issues);
    }
}
/// Two feedlines wired in series carry one signal: one S21 curve with both dips, one pair of coaxial lines.
#[test]
fn feedlines_in_series_are_one_readout_line() {
    let p = Pdk::demo();
    let mut d = Design::blank("t", "T", 6000.0, 5000.0);
    let mut add = |id: &str, kind, x, y, params: &[(&str, f64)]| d.components.push(Component { id: id.into(), kind, x, y, rot: 0, shape: None, params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect() });
    add("F1", Kind::Feedline, 1500.0, 3000.0, &[("length", 1200.0)]);
    add("F2", Kind::Feedline, 3500.0, 3000.0, &[("length", 1200.0)]);
    add("R1", Kind::Resonator, 1500.0, 2973.0, &[("f_ghz", 6.7)]);
    add("R2", Kind::Resonator, 3500.0, 2973.0, &[("f_ghz", 6.8)]);
    let feeds = |d: &Design| { let a = chip_engine::analyze(d, &p, &elaborate(d, &p).unwrap()); (a.feeds.iter().map(|f| f.resonators.len()).collect::<Vec<_>>(), a.cryostat.readout_pairs) };
    assert_eq!(feeds(&d), (vec![1, 1], 2));
    d.wires.push(Wire { id: "w1".into(), a: PinRef { c: "F1".into(), p: "b".into() }, b: PinRef { c: "F2".into(), p: "a".into() }, path: vec![] });
    assert_eq!(feeds(&d), (vec![2], 1));
}
/// Wide lattices contain rows with only a few qubits; their readout pads must still fit beside the last qubit.
#[test]
fn wide_lattices_with_sparse_rows() {
    let p = Pdk::demo();
    for (k, n) in [(Lattice::HeavyHex, 41), (Lattice::HeavySquare, 49), (Lattice::Chain, 9), (Lattice::Chain, 8)] {
        let l = elaborate(&lattice("t", "T", k, n, false).unwrap(), &p).unwrap();
        assert!(l.issues.is_empty(), "{k:?} {n}: {:?}", l.issues.first());
    }
}
/// Hertzberg et al. (npj Quantum Information 7, 129, Table 2): heavy hexagons, 14 MHz scatter, -330 MHz anharmonicity
/// give 70 %, 33 % and 8 % collision-free chips.
#[test]
fn heavy_hex_yield_matches_the_literature() {
    for (n, published) in [(23, 0.70), (65, 0.33), (127, 0.08)] {
        let (e, a) = (edges_of(Lattice::HeavyHex, n), vec![-330e6; n]);
        let f = assign_frequencies(n, &e, &a, 5.05e9).0;
        let y = chip_physics::system::collision_yield(&f, &a, &e, 14e6 / 5.05e9, 4000, 1).fraction;
        assert!((y - published).abs() < 0.04, "{n} qubits: {y}, published {published}");
    }
}