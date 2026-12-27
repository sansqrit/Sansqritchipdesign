//! Mesh convergence of the qubit capacitance matrix: raw values per mesh, and the extrapolated value the tool uses.
use chip_physics::field::*;
fn main() {
    for tpl in [true, false] {
        let kind = if tpl { chip_core::Kind::Xmon } else { chip_core::Kind::Pocket };
        let c = chip_core::Component { id: "Q".into(), kind, x: 0.0, y: 0.0, rot: 0, shape: None, params: Default::default() };
        let pins = if tpl { vec!["ro", "drive", "e", "w"] } else { vec!["ro", "drive", "sw"] };
        let f = chip_layout::field_problem(&c, &Default::default(), &pins.iter().map(|s| s.to_string()).collect()).unwrap();
        println!("{kind:?} conductors {:?}", f.names);
        for (h, hm) in [(6.0, 60.0), (4.0, 45.0), (3.0, 45.0), (2.0, 30.0), (1.5, 30.0)] {
            let t = std::time::Instant::now();
            match capacitance_mesh(&f.conductors, &f.etch, f.frame, 11.9, None, h, hm) {
                Ok(r) => println!("h {h:>4} panels {:>5} change {:.4} res {:.1e} {:>7.0?} C11 {:.3} fF, couplings {:?}", r.panels, r.mesh_change, r.residual, t.elapsed(), r.c[0][0] * 1e15, r.c[0][1..].iter().map(|v| (v * 1e19).round() / 1e4).collect::<Vec<_>>()),
                Err(e) => println!("h {h}: {e}"),
            }
        }
    }
}