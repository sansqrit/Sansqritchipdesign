//! Export of one part for Palace, the open 3D finite-element solver: a Gmsh 2.2 mesh of hexahedra and its configuration.
//! Everything is a box in this mesh, so curved edges become fine steps; `Export::step_um` says how fine.
use chip_core::{Design, Pdk};
use serde::Serialize;
use serde_json::json;
use std::fmt::Write;

pub const MAX_CELLS: usize = 1_500_000;
const SUBSTRATE: usize = 1;
const VACUUM: usize = 2;
const GROUND: usize = 3;
const SIDES: usize = 4;
const FIRST_TERMINAL: usize = 10;

#[derive(Debug, Clone, Serialize)]
pub struct Export {
    pub mesh: String,
    pub config: String,
    pub terminals: Vec<String>,
    pub cells: usize,
    /// Edges closer than this were merged, um; 0 when every edge is exact.
    pub step_um: f64,
}

/// Points between the given ones: small cells of about `h` at every given line, growing towards the middle.
/// `least`: cells between two lines at least; 3 lets the field between two edges have a shape.
fn graded(lines: &[f64], h: f64, growth: f64, at_ends: bool, least: f64) -> Vec<f64> {
    let mut out = vec![lines[0]];
    for (k, w) in lines.windows(2).enumerate() {
        let len = w[1] - w[0];
        let (left, right) = (at_ends || k > 0, at_ends || k + 2 < lines.len());
        let h = h.min(len / least);
        let (mut a, mut b, mut ha, mut hb) = (vec![], vec![], h, h);
        let (mut l, mut r) = (0.0, 0.0);
        while len - l - r > 1.7 * ha.min(hb) {
            if left && (ha <= hb || !right) { l += ha; ha *= growth; a.push(w[0] + l); } else if right { r += hb; hb *= growth; b.push(w[1] - r); } else { break; }
        }
        // the last cell in the middle must not become a sliver
        if len - l - r < 0.5 * ha.min(hb) { if a.len() > b.len() { a.pop(); } else { b.pop(); } }
        out.extend(a);
        out.extend(b.into_iter().rev());
        out.push(w[1]);
    }
    out
}
fn merged(mut v: Vec<f64>, tol: f64) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    let mut out: Vec<Vec<f64>> = vec![];
    for x in v { match out.last_mut() { Some(g) if x - g[0] <= tol => g.push(x), _ => out.push(vec![x]) } }
    out.iter().map(|g| 0.5 * (g[0] + g[g.len() - 1])).collect()
}

/// `cell_um`: size of the smallest cells, at the metal edges.
pub fn export(d: &Design, pdk: &Pdk, id: &str, cell_um: f64) -> Result<Export, String> {
    if !(0.2..=50.0).contains(&cell_um) { return Err("the cell size must be 0.2 to 50 um".into()); }
    let (f, cover) = chip_layout::solver_problem(d, id).map_err(|e| e.to_string())?;
    let all = || f.conductors.iter().flatten().chain(&f.etch);
    let axis = |lo: usize| -> (Vec<f64>, f64) {
        let mut v: Vec<f64> = all().flat_map(|r| [r[lo], r[lo + 2]]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        // curves arrive as many slabs; their steps get finer together with the cells
        let tol = if v.len() > 60 { ((v[v.len() - 1] - v[0]) / 70.0).min(cell_um) } else { 0.0 };
        let mut m = merged(v, tol);
        m.insert(0, f.frame[lo]);
        m.push(f.frame[lo + 2]);
        (graded(&m, cell_um, 1.6, false, if tol > 0.0 { 1.0 } else { 3.0 }), tol)
    };
    let ((x, tx), (y, ty)) = (axis(0), axis(1));
    let depth = pdk.stack.substrate_thickness_um;
    let roof = cover.unwrap_or(500.0);
    let mut z: Vec<f64> = {
        // fine at the metal, coarse at the bottom
        let mut v = vec![0.0];
        let (mut s, mut h) = (0.0, cell_um);
        while s + 1.5 * h < depth { s += h; h *= 1.6; v.push(-s); }
        v.push(-depth);
        v.reverse();
        v
    };
    if cover.is_some() { z.extend(&graded(&[0.0, roof], cell_um, 1.6, true, 3.0)[1..]); } else {
        let (mut s, mut h) = (0.0, cell_um);
        while s + 1.5 * h < roof { s += h; h *= 1.6; z.push(s); }
        z.push(roof);
    }
    let (nx, ny, nz) = (x.len(), y.len(), z.len());
    let cells = (nx - 1) * (ny - 1) * (nz - 1);
    if cells > MAX_CELLS { return Err(format!("the mesh would have {cells} cells; {MAX_CELLS} is the limit. Choose a larger cell size")); }
    let face = z.iter().position(|v| *v == 0.0).expect("the metal lies on a mesh plane");
    let inside = |r: &[f64; 4], px: f64, py: f64| px > r[0] && px < r[2] && py > r[1] && py < r[3];
    // what covers each cell of the metal plane
    let mut plane: Vec<usize> = Vec::with_capacity((nx - 1) * (ny - 1));
    for j in 0..ny - 1 { for i in 0..nx - 1 {
        let (px, py) = (0.5 * (x[i] + x[i + 1]), 0.5 * (y[j] + y[j + 1]));
        plane.push(f.conductors.iter().position(|c| c.iter().any(|r| inside(r, px, py))).map_or(if f.etch.iter().any(|r| inside(r, px, py)) { 0 } else { GROUND }, |k| FIRST_TERMINAL + k));
    } }
    for (k, n) in f.names.iter().enumerate() { if !plane.contains(&(FIRST_TERMINAL + k)) { return Err(format!("{id}: the piece '{n}' disappears at this cell size; choose a smaller one")); } }

    let node = |i: usize, j: usize, k: usize| 1 + i + nx * (j + ny * k);
    let mut m = String::with_capacity(cells * 70);
    let mut names: Vec<(usize, usize, String)> = vec![(2, GROUND, "ground".into()), (2, SIDES, "sides".into())];
    names.extend(f.names.iter().enumerate().map(|(k, n)| (2, FIRST_TERMINAL + k, n.clone())));
    names.extend([(3, SUBSTRATE, "substrate".into()), (3, VACUUM, "vacuum".into())]);
    let _ = write!(m, "$MeshFormat\n2.2 0 8\n$EndMeshFormat\n$PhysicalNames\n{}\n", names.len());
    for (dim, tag, n) in &names { let _ = writeln!(m, "{dim} {tag} \"{n}\""); }
    let _ = write!(m, "$EndPhysicalNames\n$Nodes\n{}\n", nx * ny * nz);
    for (k, c) in z.iter().enumerate() { for (j, b) in y.iter().enumerate() { for (i, a) in x.iter().enumerate() { let _ = writeln!(m, "{} {a:.4} {b:.4} {c:.4}", node(i, j, k)); } } }
    let mut quads: Vec<(usize, [usize; 4])> = vec![];
    for j in 0..ny - 1 { for i in 0..nx - 1 {
        let q = |k: usize| [node(i, j, k), node(i + 1, j, k), node(i + 1, j + 1, k), node(i, j + 1, k)];
        let t = plane[i + (nx - 1) * j];
        if t > 0 { quads.push((t, q(face))); }
        // the chip mount below, and the lid or the facing chip above
        quads.push((GROUND, q(0)));
        quads.push((GROUND, q(nz - 1)));
    } }
    for k in 0..nz - 1 {
        for j in 0..ny - 1 { for i in [0, nx - 1] { quads.push((SIDES, [node(i, j, k), node(i, j + 1, k), node(i, j + 1, k + 1), node(i, j, k + 1)])); } }
        for i in 0..nx - 1 { for j in [0, ny - 1] { quads.push((SIDES, [node(i, j, k), node(i + 1, j, k), node(i + 1, j, k + 1), node(i, j, k + 1)])); } }
    }
    let _ = write!(m, "$EndNodes\n$Elements\n{}\n", quads.len() + cells);
    for (e, (t, q)) in quads.iter().enumerate() { let _ = writeln!(m, "{} 3 2 {t} {t} {} {} {} {}", e + 1, q[0], q[1], q[2], q[3]); }
    let mut e = quads.len();
    for k in 0..nz - 1 { for j in 0..ny - 1 { for i in 0..nx - 1 {
        e += 1;
        let t = if k < face { SUBSTRATE } else { VACUUM };
        let _ = writeln!(m, "{e} 5 2 {t} {t} {} {} {} {} {} {} {} {}", node(i, j, k), node(i + 1, j, k), node(i + 1, j + 1, k), node(i, j + 1, k), node(i, j, k + 1), node(i + 1, j, k + 1), node(i + 1, j + 1, k + 1), node(i, j + 1, k + 1));
    } } }
    m.push_str("$EndElements\n");
    let config = json!({
        "Problem": { "Type": "Electrostatic", "Verbose": 2, "Output": format!("postpro/{id}") },
        "Model": { "Mesh": format!("{id}.msh"), "L0": 1.0e-6 },
        "Domains": { "Materials": [
            { "Attributes": [SUBSTRATE], "Permeability": 1.0, "Permittivity": pdk.stack.substrate_er },
            { "Attributes": [VACUUM], "Permeability": 1.0, "Permittivity": 1.0 }] },
        "Boundaries": {
            "Ground": { "Attributes": [GROUND] }, "ZeroCharge": { "Attributes": [SIDES] },
            "Terminal": f.names.iter().enumerate().map(|(k, _)| json!({ "Index": k + 1, "Attributes": [FIRST_TERMINAL + k] })).collect::<Vec<_>>() },
        "Solver": { "Order": 2, "Device": "CPU", "Electrostatic": { "Save": 0 }, "Linear": { "Type": "BoomerAMG", "KSPType": "CG", "Tol": 1.0e-8, "MaxIts": 200 } }
    });
    Ok(Export { mesh: m, config: serde_json::to_string_pretty(&config).unwrap() + "\n", terminals: f.names, cells, step_um: tx.max(ty) })
}

/// Mesh, configuration and a note on how to run them, as one archive.
pub fn archive(id: &str, e: &Export) -> Result<Vec<u8>, String> {
    let list: String = e.terminals.iter().enumerate().map(|(k, n)| format!("| {} | {n} |\n", k + 1)).collect();
    let step = if e.step_um > 0.0 { format!("Curved edges were replaced by steps of up to {:.1} um.\n", e.step_um) } else { String::new() };
    let note = format!("# {id} for Palace\n\nRun `palace -np 4 {id}.json` in this folder. The capacitance matrix in farads appears in `postpro/{id}/terminal-C.csv`.\nPalace is a separate program: https://awslabs.github.io/palace/\n\n| Terminal | Metal piece |\n|---|---|\n{list}\nAll other metal, the mount below the chip and the lid above are ground.\n{step}");
    crate::release::zip_of(&[(format!("{id}.msh"), e.mesh.as_bytes()), (format!("{id}.json"), e.config.as_bytes()), ("README.md".into(), note.as_bytes())]).map_err(|x| x.to_string())
}
