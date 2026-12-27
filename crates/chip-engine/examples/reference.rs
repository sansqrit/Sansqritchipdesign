//! Values that verification/ compares with independent programs, as JSON. Usage: reference OUT.json
use chip_physics::{field, pulse, system};
fn main() {
    let c = chip_core::Component { id: "Q".into(), kind: chip_core::Kind::Xmon, x: 0.0, y: 0.0, rot: 0, shape: None, params: Default::default() };
    let f = chip_layout::field_problem(&c, &Default::default(), &Default::default()).unwrap();
    let r = field::capacitance(&f.conductors, &f.etch, f.frame, 11.9, None).unwrap();
    let p = pulse::Pulse { duration: 20e-9, angle: std::f64::consts::PI, drag: 1.0, detuning: 2e6, square: false };
    let t = pulse::evolve(-250e6, 5e-6, 4e-6, 0.01, 0.02, p, 40);
    let zz = system::zz(5.0e9, -250e6, 5.06e9, -260e6, 2.5e6);
    let out = std::env::args().nth(1).expect("usage: reference OUT.json");
    std::fs::write(out, serde_json::json!({ "xmon_ff": r.c[0][0] * 1e15, "pulse": { "t": t.t, "p": t.p }, "zz_hz": zz }).to_string()).unwrap();
}