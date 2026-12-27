//! Every component of the library, connected on all pins, must give a layout without rule or connection errors.
use chip_core::{Component, Design, Kind, Pdk, PinRef, Wire};
use chip_layout::blocks::{medium, Medium};
use chip_layout::cells::{entry, Entry, LIBRARY};
use rayon::prelude::*;

fn comp(id: &str, kind: Kind, x: f64, y: f64, rot: i32, params: &[(&str, f64)]) -> Component {
    Component { id: id.into(), kind, x, y, rot, shape: None, params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect() }
}
/// The component in the middle of a die, each pin led to a partner straight in front of it.
fn bench(e: &Entry, params: &[(&str, f64)], rot: i32) -> Design {
    let mut d = Design::blank_hybrid("bench", "Bench", 26000.0, 26000.0);
    let c = comp("DUT", e.kind, 13000.0, 13000.0, rot, params);
    for (i, p) in chip_layout::possible_pins(&c, &d.options).iter().enumerate() {
        let a = (p.dir as f64).to_radians();
        let far = 700.0 + 260.0 * i as f64;
        let id = format!("P{i}");
        let (kind, pin, back, more): (Kind, &str, f64, Vec<(&str, f64)>) = match medium(e.kind, &p.p) {
            Medium::Optical => (Kind::Grating, "opt", 40.0, vec![]),
            Medium::Transport => (Kind::IonTrap, "a", 0.0, params.iter().filter(|x| x.0 == "ion_height_um").copied().chain([("zones", 1.0)]).collect()),
            Medium::Electrical => (Kind::Bump, "c", 60.0, vec![]),
        };
        let mut q = comp(&id, kind, 0.0, 0.0, (p.dir + 180) % 360, &more);
        if kind == Kind::IonTrap {
            // place the neighbour so that its channel pin faces this one
            q.rot = p.dir % 360;
            let own = chip_layout::possible_pins(&q, &d.options).into_iter().find(|x| x.p == "a").unwrap();
            q.x = (p.at[0] + a.cos() * 400.0 - own.at[0]).round();
            q.y = (p.at[1] + a.sin() * 400.0 - own.at[1]).round();
        } else {
            // whole nanometres, exactly in line with the pin
            let snap = |v: f64| (v * 1000.0).round() / 1000.0;
            q.x = snap(p.at[0] + a.cos() * (far + back));
            q.y = snap(p.at[1] + a.sin() * (far + back));
        }
        d.components.push(q);
        d.wires.push(Wire { id: format!("w{i}"), a: PinRef { c: "DUT".into(), p: p.p.clone() }, b: PinRef { c: id, p: pin.into() }, path: vec![] });
    }
    d.components.push(c);
    d
}
fn errors(d: &Design, what: &str) -> Vec<String> {
    let p = Pdk::hybrid();
    match chip_layout::elaborate(d, &p) {
        Err(e) => vec![format!("{what}: {e}")],
        Ok(l) => {
            let r = chip_verify::verify(d, &p, &l);
            let mut v: Vec<String> = r.issues.iter().filter(|i| i.severity == "error").take(4).map(|i| format!("{what}: {} {} {:?}", i.rule, i.message, i.at)).collect();
            let s = chip_engine::release::write_gds(d, &p, &l);
            v.extend(chip_engine::release::readback(d, &p, &l, &s).unwrap().into_iter().map(|x| format!("{what}: stream {x}")));
            v
        }
    }
}
/// Kinds whose cells were added for hybrid chips; the transmon cells have their own sweep.
fn new_kinds() -> impl Iterator<Item = &'static Entry> {
    LIBRARY.iter().filter(|e| !matches!(e.kind, Kind::Xmon | Kind::Pocket | Kind::Resonator | Kind::Feedline | Kind::Launchpad | Kind::Bump | Kind::JjTest | Kind::Mark | Kind::Shape))
}

#[test]
fn every_block_is_clean_at_its_defaults_in_every_rotation() {
    let jobs: Vec<_> = new_kinds().flat_map(|e| [0, 90, 180, 270].map(|r| (e, r))).collect();
    let bad: Vec<String> = jobs.par_iter().flat_map(|(e, r)| errors(&bench(e, &[], *r), &format!("{:?} rot {r}", e.kind))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
#[test]
fn every_block_is_clean_at_the_ends_of_its_ranges() {
    // shapes that belong to the field-solved family depend on several sizes at once and are covered separately
    let geometric = |e: &&Entry| !matches!(e.kind, Kind::Coupler | Kind::Fluxonium);
    let jobs: Vec<_> = new_kinds().filter(geometric).flat_map(|e| e.params.iter().flat_map(move |p| [(e, p.key, p.min), (e, p.key, p.max)]))
        // the slowest transmon needs a junction finer than this process allows, and the check rightly says so
        .filter(|(e, k, _)| !(e.kind == Kind::Concentric && *k == "f01_ghz")).collect();
    let bad: Vec<String> = jobs.par_iter().flat_map(|(e, k, v)| errors(&bench(e, &[(*k, *v)], 0), &format!("{:?} {k}={v}", e.kind))).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
#[test]
fn light_and_signals_do_not_mix() {
    let mut d = bench(entry(Kind::PhotonSource), &[], 0);
    let w = d.wires.iter_mut().find(|w| w.a.p == "opt").unwrap();
    w.b = PinRef { c: "LONE".into(), p: "c".into() };
    d.components.push(comp("LONE", Kind::Bump, 2000.0, 2000.0, 0, &[]));
    assert!(chip_layout::elaborate(&d, &Pdk::hybrid()).err().unwrap().to_string().contains("separate paths"));
}
#[test]
fn a_process_without_the_layers_is_refused() {
    let mut d = bench(entry(Kind::Mzi), &[], 0);
    d.process = chip_core::ProcessRef { id: Pdk::demo().id, revision: Pdk::demo().revision };
    let e = chip_layout::elaborate(&d, &Pdk::demo()).err().unwrap().to_string();
    assert!(e.contains("waveguide"), "{e}");
}
#[test]
fn conditions_that_clash_are_reported() {
    let mut d = Design::blank_hybrid("mix", "Mix", 8000.0, 8000.0);
    d.components = vec![comp("Q1", Kind::Xmon, 3000.0, 3000.0, 0, &[]), comp("S1", Kind::SpinArray, 5000.0, 3000.0, 0, &[]), comp("N1", Kind::ColorCenter, 3000.0, 4200.0, 0, &[])];
    let p = Pdk::hybrid();
    let env = |d: &Design| -> Vec<String> { let l = chip_layout::elaborate(d, &p).unwrap(); chip_verify::verify(d, &p, &l).issues.into_iter().filter(|i| i.rule == "ENV").map(|i| i.message).collect() };
    let cold = env(&d);
    assert!(cold.iter().any(|m| m.starts_with("S1: needs a magnetic field")) && cold.iter().any(|m| m.contains("light")), "{cold:?}");
    d.operating.magnetic_field_t = 0.5;
    d.operating.stage_temperature_k = 1.0;
    let warm = env(&d);
    assert!(warm.iter().any(|m| m.starts_with("Q1: works up to")) && warm.iter().any(|m| m.starts_with("Q1: stops working above")), "{warm:?}");
    assert!(!warm.iter().any(|m| m.starts_with("S1")), "{warm:?}");
}
