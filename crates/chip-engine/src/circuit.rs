//! The chip as an electrical circuit: capacitance matrices, junctions, resonators as LC circuits, lines, and a SPICE netlist.
use chip_core::consts::PHI0;
use chip_core::{Design, Kind};
use chip_layout::{Layout, Role};
use chip_physics::{line, qubit, H, PI};
use serde::Serialize;
use std::fmt::Write;

#[derive(Debug, Clone, Serialize)]
pub struct Junction { pub from: String, pub to: String, pub ic_a: f64, pub ej_hz: f64, pub lj_h: f64, pub count: usize, /// Inductance beside the junction, H.
    pub shunt_h: Option<f64> }
#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub id: String,
    pub kind: Kind,
    pub nodes: Vec<String>,
    /// Capacitance between each pair of pieces (positive), and to ground on the diagonal, F.
    pub mutual_f: Vec<Vec<f64>>,
    /// Maxwell matrix as the field solver gives it, F.
    pub maxwell_f: Vec<Vec<f64>>,
    pub joined: Vec<Vec<String>>,
    pub junction: Option<Junction>,
    pub c_sigma_f: Option<f64>,
    pub ec_hz: Option<f64>,
    pub mesh_change: f64,
}
/// A quarter-wave resonator near its lowest mode: a parallel LC circuit at its open end.
#[derive(Debug, Clone, Serialize)]
pub struct Tank { pub id: String, pub node: Option<String>, pub f_hz: f64, pub l_h: f64, pub c_f: f64, pub z_ohm: f64, pub length_m: f64, pub load_f: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Cable { pub id: String, pub role: Role, pub from: String, pub to: String, pub length_m: f64, pub delay_s: f64, pub c_f: f64, pub l_h: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct Circuit { pub z0_ohm: f64, pub velocity_m_s: f64, pub parts: Vec<Part>, pub resonators: Vec<Tank>, pub lines: Vec<Cable> }

pub fn circuit(l: &Layout) -> Circuit {
    let parts = l.matrices.iter().map(|m| {
        let n = m.names.len();
        let mutual_f = (0..n).map(|i| (0..n).map(|j| if i == j { m.c_f[i].iter().sum::<f64>().max(0.0) } else { (-0.5 * (m.c_f[i][j] + m.c_f[j][i])).max(0.0) }).collect()).collect();
        let q = l.qubits.iter().find(|q| q.id == m.id);
        let junction = q.map(|q| Junction {
            from: m.names[0].clone(), to: if m.names[0] == "pad1" { "pad2".into() } else { "ground".into() }, ic_a: q.ic_a, ej_hz: q.ej_hz, lj_h: qubit::lj(q.ic_a), count: q.junctions,
            shunt_h: (q.el_hz > 0.0).then(|| (PHI0 / (2.0 * PI)).powi(2) / (H * q.el_hz)),
        });
        Part { id: m.id.clone(), kind: m.kind, nodes: m.names.clone(), mutual_f, maxwell_f: m.c_f.clone(), joined: m.joined.clone(), junction, c_sigma_f: q.map(|q| q.c_sigma), ec_hz: q.map(|q| q.ec_hz), mesh_change: m.mesh_change }
    }).collect();
    let resonators = l.resonators.iter().map(|r| {
        let f = line::quarter_wave_frequency(&l.cpw, r.length_m, r.c_load);
        let c = line::quarter_wave_cap(&l.cpw, r.length_m, r.c_load, f);
        let w = 2.0 * PI * f;
        Tank { id: r.id.clone(), node: r.qubit.as_ref().map(|p| format!("{}.{}", p.c, p.p)), f_hz: f, l_h: 1.0 / (w * w * c), c_f: c, z_ohm: 1.0 / (w * c), length_m: r.length_m, load_f: r.c_load }
    }).collect();
    let lines = l.wires.iter().filter(|w| !matches!(w.role, Role::Readout | Role::Optical | Role::Transport)).map(|w| {
        let m = w.length * 1e-6;
        Cable { id: w.id.clone(), role: w.role, from: format!("{}.{}", w.a.c, w.a.p), to: format!("{}.{}", w.b.c, w.b.p), length_m: m, delay_s: m / l.cpw.v, c_f: l.cpw.c * m, l_h: l.cpw.l * m }
    }).collect();
    Circuit { z0_ohm: l.cpw.z0, velocity_m_s: l.cpw.v, parts, resonators, lines }
}

/// Netlist for SPICE programs. Junctions appear as their small-signal inductance.
pub fn spice(d: &Design, c: &Circuit) -> String {
    let mut o = String::new();
    let node = |id: &str, p: &str| if p == "ground" { "0".to_string() } else { format!("{id}_{p}") };
    let at = |s: &str| s.replace('.', "_");
    let _ = writeln!(o, "* {} - written by Sansqrit Chip from the drawn shapes", d.name.replace(['\n', '\r'], " "));
    let _ = writeln!(o, "* A junction is written as its inductance for small signals; for its nonlinear behaviour replace it by the junction model of your program.");
    let _ = writeln!(o, "* Not included: the coupling between resonators and feedlines, losses, and the inductive coupling of flux lines.");
    for p in &c.parts {
        let _ = writeln!(o, "\n* {} ({})", p.id, serde_json::to_value(p.kind).unwrap().as_str().unwrap());
        for i in 0..p.nodes.len() {
            let _ = writeln!(o, "C{}_{} {} 0 {:.6e}", p.id, p.nodes[i], node(&p.id, &p.nodes[i]), p.mutual_f[i][i]);
            for j in i + 1..p.nodes.len() { let _ = writeln!(o, "C{}_{}_{} {} {} {:.6e}", p.id, p.nodes[i], p.nodes[j], node(&p.id, &p.nodes[i]), node(&p.id, &p.nodes[j]), p.mutual_f[i][j]); }
        }
        for g in &p.joined { for q in &g[1..] { let _ = writeln!(o, "R{}_{q} {} {} 1e-6", p.id, node(&p.id, &g[0]), node(&p.id, q)); } }
        if let Some(j) = &p.junction {
            let _ = writeln!(o, "L{}_junction {} {} {:.6e} ; critical current {:.4e} A in {} junction(s)", p.id, node(&p.id, &j.from), node(&p.id, &j.to), j.lj_h, j.ic_a, j.count);
            if let Some(s) = j.shunt_h { let _ = writeln!(o, "L{}_shunt {} {} {s:.6e}", p.id, node(&p.id, &j.from), node(&p.id, &j.to)); }
        }
    }
    let _ = writeln!(o, "\n* Quarter-wave resonators: open at the qubit, shorted at the far end");
    for r in &c.resonators { let _ = writeln!(o, "T{} {} 0 0 0 Z0={:.4} TD={:.6e}", r.id, r.node.as_deref().map_or(format!("{}_open", r.id), at), c.z0_ohm, r.length_m / c.velocity_m_s); }
    let _ = writeln!(o, "\n* Lines");
    for w in &c.lines { let _ = writeln!(o, "T{} {} 0 {} 0 Z0={:.4} TD={:.6e}", w.id, at(&w.from), at(&w.to), c.z0_ohm, w.delay_s); }
    o.push_str(".end\n");
    o
}
