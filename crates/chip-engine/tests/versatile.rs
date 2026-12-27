//! Flip chips, own shapes, round transmons, circuits and the export for Palace, each on a complete chip.
use chip_core::*;
use chip_engine::{arrange, circuit, palace, templates};
use chip_layout::{elaborate, geom, gds, shapes};
use chip_verify::verify;

fn grid(n: usize, tunable: bool) -> Design {
    let mut d = templates::lattice("t", "T", templates::Lattice::Grid, n, tunable).unwrap();
    d.technology = HYBRID.into();
    d.process = ProcessRef { id: Pdk::flip().id, revision: Pdk::flip().revision };
    d
}
fn clean(d: &Design, p: &Pdk) -> chip_layout::Layout {
    let l = elaborate(d, p).unwrap();
    let r = verify(d, p, &l);
    assert_eq!(r.errors, 0, "{:#?}", r.issues.iter().filter(|i| i.severity == "error").take(6).collect::<Vec<_>>());
    let g = chip_engine::release::write_gds(d, p, &l);
    assert_eq!(chip_engine::release::readback(d, p, &l, &g).unwrap(), Vec::<String>::new());
    l
}

#[test]
fn a_lattice_becomes_a_flip_chip() {
    let p = Pdk::flip();
    let mut d = grid(6, true);
    let open = clean(&d, &p);
    d.options.flip_chip = Some(FlipChip { margin_um: 300.0, ..Default::default() });
    let l = clean(&d, &p);
    let bumps = l.extra.iter().filter(|e| e.0 == Purpose::FlipBump).count();
    let hops = l.bridges.iter().filter(|b| b.signal && b.flip).count();
    assert!(bumps > 50 && hops > 0 && l.extra.iter().any(|e| e.0 == Purpose::CapEtch), "{bumps} bumps, {hops} hops");
    // the facing ground adds capacitance: lower charging energy, lower impedance, shorter wavelength in vacuum
    for (a, b) in open.qubits.iter().zip(&l.qubits) { assert!(b.c_sigma > 1.03 * a.c_sigma && b.c_sigma < 1.6 * a.c_sigma, "{} {}", a.c_sigma, b.c_sigma); }
    assert!(l.cpw.z0 < open.cpw.z0);
    // a process without bumps cannot make it
    let mut q = d.clone();
    q.process = ProcessRef { id: Pdk::hybrid().id, revision: Pdk::hybrid().revision };
    assert!(elaborate(&q, &Pdk::hybrid()).err().unwrap().to_string().contains("indium"));
    // the edge of the facing chip must not cross a qubit
    let x = d.component("Q1").unwrap().x;
    d.options.flip_chip.as_mut().unwrap().margin_um = x;
    let l = elaborate(&d, &p).unwrap();
    assert!(verify(&d, &p, &l).issues.iter().any(|i| i.rule == "FLIP.EDGE"));
}
#[test]
fn a_bump_on_a_gap_is_found() {
    let p = Pdk::flip();
    let mut d = grid(2, false);
    d.options.flip_chip = Some(FlipChip { margin_um: 300.0, ..Default::default() });
    let mut l = elaborate(&d, &p).unwrap();
    let q = d.component("Q1").unwrap();
    // the edge of the cross
    let at = l.etch.iter().flatten().flatten().min_by_key(|v| (v.x - geom::nm(q.x)).abs().max((v.y - geom::nm(q.y)).abs())).copied().unwrap();
    l.extra.push((Purpose::FlipBump, geom::rect(-7.0, -7.0, 7.0, 7.0).iter().map(|v| geom::P::new(at.x + geom::nm(v[0]), at.y + geom::nm(v[1]))).collect()));
    assert!(verify(&d, &p, &l).issues.iter().any(|i| i.rule == "FLIP.LAND"));
}
#[test]
fn round_transmons_work_like_the_others() {
    let p = Pdk::demo();
    let mut d = templates::lattice("t", "T", templates::Lattice::Chain, 2, false).unwrap();
    d.components.iter_mut().filter(|c| c.kind == Kind::Xmon).for_each(|c| c.kind = Kind::Concentric);
    let l = clean(&d, &p);
    let a = chip_engine::analyze(&d, &p, &l);
    assert_eq!((a.qubits.len(), a.couplings.len()), (2, 1));
    for (q, c) in a.qubits.iter().zip(d.components.iter().filter(|c| c.kind == Kind::Concentric)) {
        assert!((q.f01_hz / 1e9 - c.params["f01_ghz"]).abs() < 2e-3 && q.ej_ec > 20.0 && q.readout.is_some(), "{q:?}");
    }
    let r = chip_engine::emulator::run(&chip_engine::emulator::Register::of(&a, &l), &chip_engine::emulator::Job { text: "qubit[2] q; bit[2] c; h q[0]; cx q[0],q[1]; c = measure q;".into(), shots: 400, seed: 1, on: Default::default(), qubits: vec![], frames: false }).unwrap();
    assert!(r.outcome.fidelity.unwrap() > 0.8);
}
/// A chip leaves as a mask file and one of its parts comes back as a drawing: the capacitance must be the same.
#[test]
fn a_part_survives_the_way_through_a_mask_file() {
    let p = Pdk::demo();
    let mut d = Design::blank("t", "T", 4000.0, 4000.0);
    d.options.corner_marks = false;
    d.options.flux_holes = false;
    let c = |id: &str, kind, x: f64, rot| Component { id: id.into(), kind, x, y: 2000.0, rot, shape: None, params: Default::default() };
    d.components = vec![c("J1", Kind::Capacitor, 2000.0, 0), c("A", Kind::Bump, 1300.0, 0), c("B", Kind::Bump, 2700.0, 180)];
    let w = |id: &str, a: (&str, &str), b: (&str, &str)| Wire { id: id.into(), a: PinRef { c: a.0.into(), p: a.1.into() }, b: PinRef { c: b.0.into(), p: b.1.into() }, path: vec![] };
    d.wires = vec![w("w1", ("A", "c"), ("J1", "a")), w("w2", ("J1", "b"), ("B", "c"))];
    let l = clean(&d, &p);
    let want = -l.matrices[0].c_f[0][1];
    // only the capacitor, cut where its pins are
    let (cell, _) = (shapes::capacitor(&d.components[0], &d.options), ());
    let at = geom::Place { x: 5000.0, y: -300.0, rot: 90 };
    let etch = geom::difference(&cell.gap.iter().map(|x| at.poly(x)).collect::<Vec<_>>(), &cell.metal.iter().map(|x| at.poly(x)).collect::<Vec<_>>());
    let file = gds::write("LIB", &[gds::GdsCell { name: "CAP".into(), polygons: geom::for_stream(&etch, 4000).into_iter().map(|c| (3, 7, c)).collect(), ..Default::default() }]);
    let (_, layers) = chip_layout::import::Library::read(&file).unwrap().flatten(None).unwrap();
    let s = shapes::import(&layers[&(3, 7)], false, "cap.gds").unwrap();
    assert_eq!(s.pins.iter().map(|p| p.dir).collect::<Vec<_>>(), [270, 90]);
    let mut e = d.clone();
    e.shapes.insert("cap".into(), s);
    e.components[0] = Component { kind: Kind::Shape, shape: Some("cap".into()), rot: 270, ..c("J1", Kind::Shape, 2000.0, 270) };
    e.wires = vec![w("w1", ("A", "c"), ("J1", "p1")), w("w2", ("J1", "p2"), ("B", "c"))];
    let m = clean(&e, &p);
    let got = -m.matrices[0].c_f[0][1];
    assert!((got / want - 1.0).abs() < 0.01, "{got:e} {want:e}");
    // both layouts remove the same metal
    let xor = geom::shapes_op(&l.etch, &m.etch, geom::Rule::Xor);
    assert!(xor.iter().map(geom::shape_area_um2).sum::<f64>() < 0.1);
    // a file with a drawing survives a round trip
    let f = sqc::Sqc::new(e.clone(), Some(p), None);
    assert_eq!(sqc::Sqc::from_text(&f.to_text()).unwrap().design, e);
}
#[test]
fn circuits_and_meshes() {
    let p = Pdk::demo();
    let d = templates::lattice("t", "T", templates::Lattice::Chain, 2, true).unwrap();
    let l = elaborate(&d, &p).unwrap();
    let c = circuit::circuit(&l);
    assert_eq!((c.parts.len(), c.resonators.len()), (2, 2));
    for (r, a) in c.resonators.iter().zip(&chip_engine::analyze(&d, &p, &l).qubits) {
        let f = 1.0 / (2.0 * std::f64::consts::PI * (r.l_h * r.c_f).sqrt());
        assert!((f / a.readout.as_ref().unwrap().f_hz - 1.0).abs() < 1e-9);
    }
    let q = &c.parts[0];
    // the junction and the capacitance give the plasma frequency sqrt(8 EJ EC)
    let (j, cs) = (q.junction.as_ref().unwrap(), q.c_sigma_f.unwrap());
    let f = 1.0 / (2.0 * std::f64::consts::PI * (j.lj_h * cs).sqrt());
    assert!((f / (8.0 * j.ej_hz * q.ec_hz.unwrap()).sqrt() - 1.0).abs() < 1e-6);
    let s = circuit::spice(&d, &c);
    assert!(s.ends_with(".end\n") && s.contains("LQ1_junction") && s.matches("\nT").count() == 2 + c.lines.len());
    let m = palace::export(&d, &p, "Q1", 6.0).unwrap();
    let conf: serde_json::Value = serde_json::from_str(&m.config).unwrap();
    assert_eq!(conf["Boundaries"]["Terminal"].as_array().unwrap().len(), m.terminals.len());
    assert!(m.cells > 10_000 && m.step_um == 0.0 && m.mesh.ends_with("$EndElements\n"));
    assert!(palace::export(&d, &p, "R1", 6.0).is_err() && palace::export(&d, &p, "nobody", 6.0).is_err() && palace::export(&d, &p, "Q1", 0.0).is_err());
    assert_eq!(palace::archive("Q1", &m).unwrap(), palace::archive("Q1", &m).unwrap());
}
#[test]
fn an_arrangement_builds_and_runs() {
    let p = Pdk::demo();
    let text = "qubit[6] q; bit[6] c; h q[0]; cx q[0],q[5]; cx q[5],q[2]; cx q[2],q[4]; cx q[4],q[1]; cx q[1],q[3]; cx q[3],q[0]; c = measure q;";
    let a = arrange::arrange("a", "A", text, true).unwrap();
    assert!(a.swaps == 0 && a.swaps_plain_grid > 0);
    let l = clean(&a.design, &p);
    let reg = chip_engine::emulator::Register::of(&chip_engine::analyze(&a.design, &p, &l), &l);
    let r = chip_engine::emulator::run(&reg, &chip_engine::emulator::Job { text: text.into(), shots: 100, seed: 1, on: Default::default(), qubits: (1..=6).map(|k| format!("Q{k}")).collect(), frames: false }).unwrap();
    assert_eq!(r.swaps, 0);
}
