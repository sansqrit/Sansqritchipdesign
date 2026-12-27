//! Turns a design document into physical geometry.
pub mod blocks;
pub mod cells;
pub mod geom;
pub mod gds;
pub mod import;
pub mod route;
pub mod shapes;

use cells::{param, Cell, JjSite};
use chip_core::{ChipError, bad, Component, Design, Kind, Pdk, PinRef, Purpose, Result};
use chip_physics::{field, line, qubit};
use geom::{Contour, Place, Shape, P};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Feedline,
    Readout,
    Drive,
    Flux,
    Coupler,
    Other,
    /// Light in a waveguide. It may pass under or over the metal.
    Optical,
    /// Channel through which ions move.
    Transport,
}
#[derive(Debug, Clone, Serialize)]
pub struct WireGeo {
    pub id: String,
    pub role: Role,
    pub a: PinRef,
    pub b: PinRef,
    /// Corner points of the centre line, um.
    pub points: Vec<[f64; 2]>,
    pub length: f64,
    pub min_radius: f64,
    pub routed: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct QubitGeo {
    pub id: String,
    pub kind: Kind,
    /// Inductive energy of the shunt array over h; 0 for transmons.
    pub el_hz: f64,
    pub tunable: bool,
    pub asymmetry: f64,
    /// Total capacitance seen by the junction, F, junction included.
    pub c_sigma: f64,
    pub c_junction: f64,
    /// Effective coupling capacitance to each connected pin, F.
    pub c_couple: BTreeMap<String, f64>,
    /// Capacitance of each pad to everything else, F: the load it puts on its line.
    pub c_load: BTreeMap<String, f64>,
    pub ec_hz: f64,
    pub ej_hz: f64,
    pub ic_a: f64,
    pub jj_side_um: f64,
    pub junctions: usize,
    pub flux_mutual_h: f64,
    pub mesh_change: f64,
    pub gap_um: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct ResonatorGeo {
    pub id: String,
    pub qubit: Option<PinRef>,
    pub feedline: Option<String>,
    pub f_target: f64,
    pub length_m: f64,
    pub length_wanted_m: f64,
    pub coupler_m: f64,
    pub c_load: f64,
    pub coupling_k: f64,
    pub runs: usize,
    pub amplitude: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct PinGeo {
    pub c: String,
    pub p: String,
    pub at: [f64; 2],
    pub dir: i32,
}
#[derive(Debug, Clone)]
pub struct Bridge {
    pub signal: bool,
    pub pads: [Contour; 2],
    pub span: Contour,
    pub probes: [P; 2],
    pub span_um: f64,
    pub at: [f64; 2],
    /// Runs over the facing chip on two bumps instead of through the air.
    pub flip: bool,
}
#[derive(Debug, Clone)]
pub struct JjGeo {
    pub component: String,
    pub probes: [P; 2],
    pub nets: [String; 2],
    pub side_um: f64,
    pub at: [f64; 2],
    pub count: usize,
}
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub rule: String,
    pub severity: &'static str,
    pub message: String,
    pub at: Option<[f64; 2]>,
    pub objects: Vec<String>,
}
impl Issue {
    pub fn new(rule: &str, severity: &'static str, message: String, at: Option<[f64; 2]>, objects: &[&str]) -> Issue {
        Issue { rule: rule.into(), severity, message, at, objects: objects.iter().map(|s| s.to_string()).collect() }
    }
}

/// Capacitances between the metal pieces of one part, ground as the reference.
#[derive(Debug, Clone, Serialize)]
pub struct CapMatrix {
    pub id: String,
    pub kind: Kind,
    pub names: Vec<String>,
    pub c_f: Vec<Vec<f64>>,
    /// Pins of an own shape that sit on the same piece of metal; the first one names the piece.
    pub joined: Vec<Vec<String>>,
    pub mesh_change: f64,
}
pub struct Layout {
    pub die: [i32; 4],
    pub etch: Vec<Shape>,
    pub extra: Vec<(Purpose, Contour)>,
    pub bridges: Vec<Bridge>,
    pub junctions: Vec<JjGeo>,
    /// Net name and a point that must lie on its metal.
    pub probes: Vec<(String, P)>,
    pub pins: Vec<PinGeo>,
    pub boxes: BTreeMap<String, [f64; 4]>,
    pub wires: Vec<WireGeo>,
    pub qubits: Vec<QubitGeo>,
    pub matrices: Vec<CapMatrix>,
    /// Area under the facing chip, um.
    pub cap: Option<[f64; 4]>,
    pub resonators: Vec<ResonatorGeo>,
    pub labels: Vec<(String, P)>,
    pub issues: Vec<Issue>,
    pub cpw: line::Line,
}

fn cached_field(f: &cells::FieldProblem, er: f64, cover: Option<f64>) -> std::result::Result<field::CapResult, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, field::CapResult>>> = OnceLock::new();
    let key = format!("{er}|{cover:?}|{:?}|{:?}|{:?}", f.conductors, f.etch, f.frame);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap().get(&key) {
        return Ok(r.clone());
    }
    let r = field::capacitance(&f.conductors, &f.etch, f.frame, er, cover)?;
    let mut c = cache.lock().unwrap();
    if c.len() > 500 {
        c.clear();
    }
    c.insert(key, r.clone());
    Ok(r)
}
fn cached_pair(w: f64, g: f64, web: f64, er: f64, cover: Option<f64>) -> f64 {
    static CACHE: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();
    *CACHE.get_or_init(Default::default).lock().unwrap().entry(format!("{w}|{g}|{web}|{er}|{cover:?}")).or_insert_with(|| line::cpw_pair_coupling(w, g, web, er, cover))
}
/// Junction capacitance, Josephson energy (Hz) and critical current that give `f01` on a shape with capacitance `geo`.
fn cached_junction(f01: f64, geo: f64, pdk: &Pdk) -> Option<[f64; 3]> {
    static CACHE: OnceLock<Mutex<HashMap<String, [f64; 3]>>> = OnceLock::new();
    let s = &pdk.stack;
    let key = format!("{f01}|{geo:e}|{}|{}", s.jc_ua_um2, s.jj_cap_ff_um2);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(r) = cache.lock().unwrap().get(&key) {
        return Some(*r);
    }
    // junction area and its own capacitance depend on each other; a few passes settle it
    let (mut cj, mut ej, mut ic) = (0.0, 0.0, 0.0);
    for _ in 0..8 {
        ej = qubit::ej_for_f01(f01, qubit::ec_hz(geo + cj))?;
        ic = qubit::ic_from_ej(ej);
        cj = ic * 1e6 / s.jc_ua_um2 * s.jj_cap_ff_um2 * 1e-15;
    }
    let mut c = cache.lock().unwrap();
    if c.len() > 20_000 {
        c.clear();
    }
    c.insert(key, [cj, ej, ic]);
    Some([cj, ej, ic])
}
pub fn film(pdk: &Pdk) -> line::Film {
    line::Film { thickness_m: pdk.stack.metal_thickness_nm * 1e-9, tc: pdk.stack.metal_tc_k, lambda0_m: pdk.stack.metal_lambda0_nm * 1e-9 }
}
/// Room-temperature resistance is set by the electrode gap.
pub fn jj_gap(pdk: &Pdk) -> f64 {
    line::Film { thickness_m: 1e-7, tc: pdk.stack.jj_tc_k, lambda0_m: 5e-8 }.gap(0.02)
}

/// Reduce the capacitance matrix to what the junction sees. Returns (C_sigma, coupling per pin, load per pin).
fn reduce(f: &cells::FieldProblem, r: &field::CapResult) -> (f64, BTreeMap<String, f64>, BTreeMap<String, f64>) {
    let c = &r.c;
    let floating = f.names[0] == "pad1";
    let first = if floating { 2 } else { 1 };
    let (mut couple, mut load) = (BTreeMap::new(), BTreeMap::new());
    // charge moves from pad1 to pad2 with no net island charge: v1 = 1 - s, v2 = -s
    let (sigma, v) = if floating {
        let (c11, c22, c12) = (c[0][0], c[1][1], c[0][1]);
        let s = (c11 + c12) / (c11 + c22 + 2.0 * c12);
        ((c11 * c22 - c12 * c12) / (c11 + c22 + 2.0 * c12), [1.0 - s, -s])
    } else {
        (c[0][0], [1.0, 0.0])
    };
    for i in first..f.names.len() {
        let induced = -(c[i][0] * v[0] + if floating { c[i][1] * v[1] } else { 0.0 });
        couple.insert(f.names[i].clone(), induced.abs());
        load.insert(f.names[i].clone(), c[i][i]);
    }
    (sigma, couple, load)
}

#[derive(Default)]
struct Nets(HashMap<String, String>);
impl Nets {
    fn root(&self, s: &str) -> String {
        let mut s = s;
        while let Some(u) = self.0.get(s) {
            s = u;
        }
        s.to_string()
    }
    fn join(&mut self, a: &str, b: &str) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.0.insert(a.clone().max(b.clone()), a.min(b));
        }
    }
}

fn role(d: &Design, a: &PinRef, b: &PinRef) -> Role {
    let k = |p: &PinRef| d.component(&p.c).map(|c| c.kind);
    let (ka, kb) = (k(a), k(b));
    let has = |n: &str| a.p == n || b.p == n;
    match ka.map(|k| blocks::medium(k, &a.p)) {
        Some(blocks::Medium::Optical) => return Role::Optical,
        Some(blocks::Medium::Transport) => return Role::Transport,
        _ => {}
    }
    let couples = |k: Option<Kind>| k.is_some_and(|k| k.holds_qubits() || k == Kind::Coupler);
    if has("ro") || has("q") {
        Role::Readout
    } else if has("drive") {
        Role::Drive
    } else if has("flux") {
        Role::Flux
    } else if couples(ka) && couples(kb) {
        Role::Coupler
    } else if [ka, kb].contains(&Some(Kind::Feedline)) || (ka == Some(Kind::Launchpad) && kb == Some(Kind::Launchpad)) {
        Role::Feedline
    } else {
        Role::Other
    }
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn along(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    let l = dist(a, b);
    [a[0] + (b[0] - a[0]) * t / l, a[1] + (b[1] - a[1]) * t / l]
}
/// Split a polyline at crossings; each cut removes `h` on both sides of a point on segment `seg`.
fn split(path: &[[f64; 2]], cuts: &[(usize, f64)], h: f64) -> Vec<Vec<[f64; 2]>> {
    let mut out = vec![];
    let mut cur = vec![path[0]];
    for i in 0..path.len() - 1 {
        for (_, t) in cuts.iter().filter(|c| c.0 == i) {
            cur.push(along(path[i], path[i + 1], t - h));
            out.push(std::mem::take(&mut cur));
            cur.push(along(path[i], path[i + 1], t + h));
        }
        cur.push(path[i + 1]);
    }
    out.push(cur);
    out
}

const STITCH: f64 = 300.0;
/// Ground metal kept on each side of the line under a crossover, and the size of the landing blocks.
const CROSS_MARGIN: f64 = 12.0;

pub fn elaborate(d: &Design, pdk: &Pdk) -> Result<Layout> {
    d.validate()?;
    let t0 = std::time::Instant::now();
    let lap = |what: &str| if std::env::var("CHIP_TIMING").is_ok() { eprintln!("layout: {what} at {:?}", t0.elapsed()) };
    let o = &d.options;
    let (cw, cg) = (o.cpw_width, o.cpw_gap);
    let er = pdk.stack.substrate_er;
    let t_op = d.operating.stage_temperature_k;
    let flip = o.flip_chip.as_ref();
    if flip.is_some() && pdk.find_layer(Purpose::FlipBump).is_none() {
        return bad(format!("the process {} has no indium bumps for a facing chip. Choose one that has, such as sansqrit-demo-flip", pdk.id));
    }
    let cap = flip.map(|f| [f.margin_um, f.margin_um, d.die.width - f.margin_um, d.die.height - f.margin_um]);
    let under_cap = |p: [f64; 2]| cap.is_some_and(|b| p[0] > b[0] && p[0] < b[2] && p[1] > b[1] && p[1] < b[3]);
    let height = flip.map(|f| f.gap_um);
    let cpw = line::cpw_covered(cw * 1e-6, cg * 1e-6, er, height.map(|h| h * 1e-6), film(pdk), t_op);
    let mut issues: Vec<Issue> = vec![];
    let mut used: HashMap<&str, BTreeSet<String>> = HashMap::new();
    let mut nets = Nets::default();
    let pn = |p: &PinRef| format!("{}.{}", p.c, p.p);
    for w in &d.wires {
        for p in [&w.a, &w.b] {
            let c = d.component(&p.c).expect("validated");
            if !cells::entry(c.kind).pins.iter().any(|x| x.0 == p.p) {
                return bad(format!("wire {}: {} has no pin '{}'", w.id, p.c, p.p));
            }
            if p.p == "flux" && !cells::is_tunable(c) {
                return bad(format!("wire {}: {} is not flux tunable, so it has no flux pin", w.id, p.c));
            }
            used.entry(&p.c).or_default().insert(p.p.clone());
        }
        let m = |p: &PinRef| blocks::medium(d.component(&p.c).expect("validated").kind, &p.p);
        if m(&w.a) != m(&w.b) {
            return bad(format!("wire {}: {} and {} cannot be joined; light, ions and electrical signals need separate paths", w.id, pn(&w.a), pn(&w.b)));
        }
        if m(&w.a) == blocks::Medium::Electrical {
            nets.join(&pn(&w.a), &pn(&w.b));
        }
    }
    let none = BTreeSet::new();

    // ── cells except resonators, with field solutions for the qubits ──
    let mut built: Vec<(usize, Cell)> = vec![];
    let mut qubits = vec![];
    let mut matrices = vec![];
    for (i, c) in d.components.iter().enumerate() {
        cells::check_params(c)?;
        let u = used.get(c.id.as_str()).unwrap_or(&none);
        let q = |k| param(c, k);
        let cover = height.filter(|_| under_cap([c.x, c.y]));
        let matrix = |f: &cells::FieldProblem, r: &field::CapResult| CapMatrix { id: c.id.clone(), kind: c.kind, names: f.names.clone(), c_f: r.c.clone(), joined: vec![], mesh_change: r.mesh_change };
        let mut cell = match c.kind {
            Kind::Resonator => continue,
            Kind::Xmon | Kind::Pocket | Kind::Concentric | Kind::Coupler | Kind::Fluxonium => {
                let (mut cell, sites, loop_h, flux_r) = if c.kind.is_cross() {
                    let (a, g) = cells::xmon(c, o, u)?;
                    (a, g.sites, g.loop_h, g.flux_r)
                } else if c.kind == Kind::Concentric {
                    let (a, s) = shapes::concentric(c, o, u)?;
                    (a, s, 0.0, 1.0)
                } else {
                    let (a, s) = cells::pocket(c, o, u)?;
                    (a, s, 0.0, 1.0)
                };
                let f = field_problem(c, o, u)?;
                let r = cached_field(&f, er, cover).map_err(|e| chip_core::ChipError::Invalid(format!("{}: {e}", c.id)))?;
                matrices.push(matrix(&f, &r));
                let (geo, couple, load) = reduce(&f, &r);
                let tunable = cells::is_tunable(c);
                let asym = if tunable { q("asymmetry") } else { 0.0 };
                let fluxonium = c.kind == Kind::Fluxonium;
                let [cj, ej, ic] = if fluxonium {
                    let ic = qubit::ic_from_ej(q("ej_ghz") * 1e9);
                    [ic * 1e6 / pdk.stack.jc_ua_um2 * pdk.stack.jj_cap_ff_um2 * 1e-15, q("ej_ghz") * 1e9, ic]
                } else {
                    let f01 = q("f01_ghz") * 1e9;
                    cached_junction(f01, geo, pdk).ok_or_else(|| chip_core::ChipError::Invalid(format!("{}: no junction gives {} GHz with this shape", c.id, f01 / 1e9)))?
                };
                let area = ic * 1e6 / pdk.stack.jc_ua_um2;
                let island = if c.kind.is_cross() { ["island".to_string(), String::new()] } else { ["pad2".into(), "pad1".into()] };
                let mut side0 = 0.0;
                for (k, s) in sites.iter().enumerate() {
                    let share = if tunable { 0.5 * (1.0 + if k == 0 { asym } else { -asym }) } else { 1.0 };
                    let side = (area * share).sqrt();
                    if k == 0 { side0 = side; }
                    cells::junction(&mut cell, JjSite { ..*s }, side, island.clone());
                }
                let el = if fluxonium { q("el_ghz") * 1e9 } else { 0.0 };
                if fluxonium {
                    let n = q("array").round();
                    let side = (qubit::ic_from_ej(el * n) * 1e6 / pdk.stack.jc_ua_um2).sqrt();
                    cells::array(&mut cell, 30.0, q("pad_gap"), n as usize, side, ["pad2".into(), "pad1".into()]);
                }
                qubits.push(QubitGeo {
                    id: c.id.clone(), kind: c.kind, el_hz: el, tunable, asymmetry: asym, c_sigma: geo + cj, c_junction: cj, c_couple: couple, c_load: load,
                    ec_hz: qubit::ec_hz(geo + cj), ej_hz: ej, ic_a: ic, jj_side_um: side0, junctions: sites.len(),
                    // the shorted tip splits the current between two return paths, hence one half
                    flux_mutual_h: if tunable && u.contains("flux") { 0.5 * chip_physics::system::wire_loop_mutual(loop_h * 1e-6, flux_r * 1e-6, q("arm_gap") * 1e-6) } else { 0.0 },
                    mesh_change: r.mesh_change, gap_um: q(if c.kind.is_cross() { "arm_gap" } else if c.kind == Kind::Concentric { "ring_gap" } else { "pad_gap" }),
                });
                cell
            }
            Kind::Feedline | Kind::Launchpad | Kind::Bump | Kind::JjTest | Kind::Mark => cells::simple(c, o),
            Kind::Capacitor | Kind::Shape => {
                let (cell, joined) = if c.kind == Kind::Shape { shapes::drawing(c, &d.shapes[c.shape.as_ref().expect("validated")], o)? } else { (shapes::capacitor(c, o), vec![]) };
                for g in &joined { g.windows(2).for_each(|p| nets.join(&format!("{}.{}", c.id, p[0]), &format!("{}.{}", c.id, p[1]))); }
                if let Some(p) = u.iter().find(|p| !cell.pins.iter().any(|x| x.name == p.as_str())) { return bad(format!("{}: its drawing has no pin '{p}'", c.id)); }
                let f = if c.kind == Kind::Shape { cell.field.clone() } else { Some(field_problem(c, o, u)?) };
                if let Some(f) = f {
                    match cached_field(&f, er, cover) {
                        Ok(r) => matrices.push(CapMatrix { joined: joined.iter().map(|g| g.iter().map(|p| p.to_string()).collect()).collect(), ..matrix(&f, &r) }),
                        Err(e) => issues.push(Issue::new("FIELD.SIZE", "warning", format!("{}: no capacitances, because {e}. The export for Palace can take over", c.id), Some([c.x, c.y]), &[&c.id])),
                    }
                }
                cell
            }
            _ => blocks::block(c, o, u)?,
        };
        if let Some((p, _)) = cell.extra.iter().find(|x| pdk.find_layer(x.0).is_none()) {
            let p = serde_json::to_value(p).expect("plain name");
            return bad(format!("{}: the process {} has no layer for \"{}\". Choose a process that has one, such as sansqrit-demo-hybrid", c.id, pdk.id, p.as_str().unwrap_or("")));
        }
        if c.kind == Kind::Feedline {
            nets.join(&format!("{}.a", c.id), &format!("{}.b", c.id));
        }
        cell.field = None;
        built.push((i, cell));
    }
    let place = |c: &Component| Place { x: c.x, y: c.y, rot: c.rot };
    let mut pins: Vec<PinGeo> = built.iter().flat_map(|(i, cell)| {
        let c = &d.components[*i];
        cell.pins.iter().map(move |p| PinGeo { c: c.id.clone(), p: p.name.into(), at: place(c).at(p.at), dir: (p.dir + c.rot) % 360 })
    }).collect();
    let mut boxes: BTreeMap<String, [f64; 4]> = BTreeMap::new();
    let bb = |pts: &[[f64; 2]]| pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
    for (i, cell) in &built {
        let c = &d.components[*i];
        let pts: Vec<[f64; 2]> = if c.kind == Kind::Feedline {
            let h = param(c, "length") / 2.0;
            geom::rect(-h, -cw / 2.0 - cg, h, cw / 2.0 + cg)
        } else {
            cell.gap.iter().chain(&cell.outline).flatten().copied().collect()
        };
        boxes.insert(c.id.clone(), bb(&pts.iter().map(|p| place(c).at(*p)).collect::<Vec<_>>()));
    }

    lap("fields");
    // ── feedline straights act as wires that everything else may only cross ──
    let mut lines: Vec<WireGeo> = vec![];
    for c in d.components.iter().filter(|c| c.kind == Kind::Feedline) {
        let h = param(c, "length") / 2.0;
        let r = |p: &str| PinRef { c: c.id.clone(), p: p.into() };
        lines.push(WireGeo { id: c.id.clone(), role: Role::Feedline, a: r("a"), b: r("b"), points: vec![place(c).at([-h, 0.0]), place(c).at([h, 0.0])], length: 2.0 * h, min_radius: 1e9, routed: true });
    }
    let fixed_lines = lines.len();

    // ── resonators: choose the number of runs, route, then trim the amplitude to the exact length ──
    struct Res<'a> { c: &'a Component, qubit: Option<PinRef>, wire: Option<usize>, load: f64, want: f64, runs: usize, a: f64 }
    let mut res: Vec<Res> = d.components.iter().filter(|c| c.kind == Kind::Resonator).map(|c| {
        cells::check_params(c)?;
        let w = d.wires.iter().position(|w| w.a.c == c.id || w.b.c == c.id);
        let far = w.map(|w| if d.wires[w].a.c == c.id { d.wires[w].b.clone() } else { d.wires[w].a.clone() });
        let load = far.as_ref().and_then(|p| qubits.iter().find(|q: &&QubitGeo| q.id == p.c)?.c_load.get(&p.p).copied()).unwrap_or(0.0);
        if param(c, "coupler_length") + cw + 2.0 * cg > param(c, "width") {
            return bad(format!("{}: the meander must be at least as wide as the feedline coupler", c.id));
        }
        let want = line::quarter_wave_length(&cpw, param(c, "f_ghz") * 1e9, load) * 1e6;
        Ok(Res { c, qubit: far, wire: w, load, want, runs: 0, a: 0.0 })
    }).collect::<Result<_>>()?;
    let body = |c: &Component, runs: usize, a: f64| geom::fillet(&cells::resonator_path(param(c, "coupler_length"), param(c, "pitch"), runs, a, false), param(c, "pitch") / 2.0).1;
    let fit = |c: &Component, length: f64, runs: usize| -> Option<f64> {
        let (lo, hi) = (param(c, "pitch"), param(c, "width") / 2.0 - cw / 2.0 - cg);
        let (a, b) = (body(c, runs, lo), body(c, runs, hi));
        (runs >= 2 && a <= length && length <= b).then(|| lo + (hi - lo) * (length - a) / (b - a))
    };
    let q_pin = |c: &Component, runs: usize| PinGeo { c: c.id.clone(), p: "q".into(), at: place(c).at([0.0, -((runs + 1) as f64) * param(c, "pitch")]), dir: (270 + c.rot) % 360 };
    for r in res.iter_mut() {
        let far = r.qubit.as_ref().and_then(|p| pins.iter().find(|x| x.c == p.c && x.p == p.p)).map(|p| p.at);
        r.runs = (2..200).find(|&n| {
            let wire = far.map_or(0.0, |f| { let p = q_pin(r.c, n).at; (p[0] - f[0]).abs() + (p[1] - f[1]).abs() });
            fit(r.c, r.want - wire, n).is_some()
        }).unwrap_or(2);
    }
    let base_pins = pins.len();
    let wire_box = |r: &Res| {
        let (h, top) = (param(r.c, "width") / 2.0, cw / 2.0 + cg);
        bb(&geom::rect(-h, -((r.runs + 1) as f64) * param(r.c, "pitch"), h, top).iter().map(|p| place(r.c).at(*p)).collect::<Vec<_>>())
    };
    let mut routed: Vec<WireGeo> = vec![];
    for round in 0..6 {
        pins.truncate(base_pins);
        for r in &res {
            pins.push(q_pin(r.c, r.runs));
            boxes.insert(r.c.id.clone(), wire_box(r));
        }
        let fresh = route_all(d, &pins, &boxes, &lines, cw, cg);
        let mut again = false;
        for r in res.iter_mut() {
            let wl = r.wire.map_or(0.0, |w| fresh[w].length);
            if let Some(a) = fit(r.c, r.want - wl, r.runs) {
                r.a = a;
            } else if round < 5 {
                // step towards a run count that can absorb the actual wire length
                match (2..200).find(|&n| fit(r.c, r.want - wl, n).is_some()) {
                    Some(n) if n != r.runs => { r.runs = n; again = true; }
                    _ => r.a = param(r.c, "pitch"),
                }
            }
        }
        routed = fresh;
        if !again {
            break;
        }
    }
    lines.extend(routed);

    lap("routing");
    // ── polygons ──
    let (mut metal, mut gap): (Vec<Contour>, Vec<Contour>) = (vec![], vec![]);
    let mut extra: Vec<(Purpose, Contour)> = vec![];
    let mut probes: Vec<(String, P)> = vec![];
    let mut junctions = vec![];
    let mut labels = vec![];
    let up = |p: [f64; 2]| geom::pt(p[0], p[1]);
    for (i, cell) in &built {
        let c = &d.components[*i];
        let pl = place(c);
        let net = |n: &str| if n.is_empty() { String::new() } else { nets.root(&format!("{}.{n}", c.id)) };
        metal.extend(cell.metal.iter().map(|p| pl.poly(p)));
        gap.extend(cell.gap.iter().map(|p| pl.poly(p)));
        extra.extend(cell.extra.iter().map(|(l, p)| (*l, pl.poly(p))));
        probes.extend(cell.probes.iter().map(|(n, p)| (net(n), up(pl.at(*p)))));
        for j in &cell.junctions {
            junctions.push(JjGeo { component: c.id.clone(), probes: [up(pl.at(j.a)), up(pl.at(j.b))], nets: [net(&j.nets[0]), net(&j.nets[1])], side_um: j.side, at: pl.at(j.at), count: j.count });
        }
        labels.push((c.id.clone(), geom::pt(c.x, c.y)));
    }
    let mut resonators = vec![];
    for r in &res {
        let c = r.c;
        let pl = place(c);
        let path = cells::resonator_path(param(c, "coupler_length"), param(c, "pitch"), r.runs, r.a.max(param(c, "pitch")), false);
        let (nodes, blen, _) = geom::fillet(&path.iter().map(|p| pl.at(*p)).collect::<Vec<_>>(), param(c, "pitch") / 2.0);
        metal.push(geom::strip(&nodes, cw));
        gap.push(geom::strip(&nodes, cw + 2.0 * cg));
        let h = param(c, "coupler_length") / 2.0;
        extra.push((Purpose::LvsCut, pl.poly(&geom::rect(-h, -cw / 2.0 - cg, -h + 1.0, cw / 2.0 + cg))));
        probes.push((nets.root(&format!("{}.q", c.id)), up(pl.at([h / 2.0, 0.0]))));
        labels.push((c.id.clone(), geom::pt(c.x, c.y)));
        let wl = r.wire.map_or(0.0, |w| lines[fixed_lines + w].length);
        let total = blen + wl;
        if (total - r.want).abs() > 1.0 {
            issues.push(Issue::new("RES.LENGTH", "error", format!("{}: the resonator is {:.0} um long but {:.3} GHz needs {:.0} um. Move it closer to the qubit, or change its width or target frequency", c.id, total, param(c, "f_ghz"), r.want), Some([c.x, c.y]), &[&c.id]));
        }
        // the feedline beside the coupler, from the drawn positions
        let (e0, e1) = (pl.at([-h, 0.0]), pl.at([h, 0.0]));
        let vertical = (e0[0] - e1[0]).abs() < 1e-9;
        let (n, t) = if vertical { (0, 1) } else { (1, 0) };
        let mut best: Option<(f64, String)> = None;
        for l in lines.iter().filter(|l| l.role == Role::Feedline) {
            for s in l.points.windows(2) {
                if (s[0][n] - s[1][n]).abs() > 1e-9 || s[0][t].min(s[1][t]) > e0[t].min(e1[t]) || s[0][t].max(s[1][t]) < e0[t].max(e1[t]) {
                    continue;
                }
                let web = (s[0][n] - e0[n]).abs() - cw - 2.0 * cg;
                if web > 0.5 && web < 60.0 && best.as_ref().is_none_or(|b| web < b.0) {
                    best = Some((web, l.id.clone()));
                }
            }
        }
        if best.is_none() {
            issues.push(Issue::new("RES.FEEDLINE", "error", format!("{}: no feedline runs beside its coupler, so it cannot be read out. Drop it on a feedline to snap it into place", c.id), Some([c.x, c.y]), &[&c.id]));
        }
        if r.qubit.is_none() {
            issues.push(Issue::new("ERC.OPEN", "warning", format!("{}: not connected to a qubit", c.id), Some([c.x, c.y]), &[&c.id]));
        }
        resonators.push(ResonatorGeo {
            id: c.id.clone(), qubit: r.qubit.clone(), coupling_k: best.as_ref().map_or(0.0, |b| cached_pair(cw, cg, (b.0 * 1000.0).round() / 1000.0, er, height)), feedline: best.map(|b| b.1),
            f_target: param(c, "f_ghz") * 1e9, length_m: total * 1e-6, length_wanted_m: r.want * 1e-6, coupler_m: 2.0 * h * 1e-6, c_load: r.load, runs: r.runs, amplitude: r.a,
        });
    }

    lap("resonators");
    // ── crossings: the less sensitive line hops over on an airbridge ──
    let under = cw / 2.0 + cg;
    let s0 = under + CROSS_MARGIN + 6.0;
    let mut cuts: Vec<Vec<(usize, f64)>> = vec![vec![]; lines.len()];
    let mut bridges: Vec<Bridge> = vec![];
    let mut crossed: Vec<[f64; 2]> = vec![];
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            let over = |r: Role| matches!(r, Role::Optical | Role::Transport);
            if over(lines[i].role) || over(lines[j].role) {
                continue;
            }
            for (si, a) in lines[i].points.windows(2).enumerate() {
                for (sj, b) in lines[j].points.windows(2).enumerate() {
                    let (u, v) = ([a[1][0] - a[0][0], a[1][1] - a[0][1]], [b[1][0] - b[0][0], b[1][1] - b[0][1]]);
                    let den = u[0] * v[1] - u[1] * v[0];
                    let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
                    if den.abs() < 1e-6 * lu * lv {
                        continue;
                    }
                    let w = [b[0][0] - a[0][0], b[0][1] - a[0][1]];
                    let (s, t) = ((w[0] * v[1] - w[1] * v[0]) / den, (w[0] * u[1] - w[1] * u[0]) / den);
                    if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&t) {
                        continue;
                    }
                    let at = along(a[0], a[1], s * lu);
                    let hop_j = lines[j].role >= lines[i].role;
                    let (hop, seg, pos, len) = if hop_j { (j, sj, t * lv, lv) } else { (i, si, s * lu, lu) };
                    let square = den.abs() > 0.9999 * lu * lv;
                    let corner = |k: usize, n: usize| if k == 0 || k == n { 0.0 } else { o.bend_radius };
                    let n = lines[hop].points.len() - 1;
                    let room = pos - corner(seg, n) > s0 + 27.0 && len - pos - corner(seg + 1, n) > s0 + 27.0;
                    let lone = !cuts[hop].iter().any(|c| c.0 == seg && (c.1 - pos).abs() < 2.0 * s0 + 60.0);
                    if !(square && room && lone) {
                        issues.push(Issue::new("CROSS", "error", format!("{} and {} cross too close to a bend, an end or another crossing for an airbridge", lines[i].id, lines[j].id), Some(at), &[&lines[i].id, &lines[j].id]));
                        continue;
                    }
                    cuts[hop].push((seg, pos));
                    crossed.push(at);
                    let p = &lines[hop].points;
                    let e = [(p[seg + 1][0] - p[seg][0]) / len, (p[seg + 1][1] - p[seg][1]) / len];
                    let bx = |x0: f64, x1: f64, h: f64| -> Contour {
                        geom::rect(x0, -h, x1, h).iter().map(|q| geom::pt(at[0] + e[0] * q[0] - e[1] * q[1], at[1] + e[1] * q[0] + e[0] * q[1])).collect()
                    };
                    for sg in [-1.0, 1.0] {
                        metal.push(bx(sg * s0, sg * (s0 + 20.0), 10.0));
                        gap.push(bx(sg * (s0 - 6.0), sg * (s0 + 26.0), 16.0));
                    }
                    let probe = |x: f64| geom::pt(at[0] + e[0] * x, at[1] + e[1] * x);
                    let flip = under_cap([at[0] - s0 - 26.0, at[1] - s0 - 26.0]) && under_cap([at[0] + s0 + 26.0, at[1] + s0 + 26.0]);
                    if flip {
                        // a short line on the facing chip, in an opening of its ground
                        let hop = [bx(-s0 - 17.0, s0 + 17.0, cw / 2.0), bx(-s0 - 20.0, -s0, 10.0), bx(s0, s0 + 20.0, 10.0)];
                        extra.extend(geom::for_stream(&geom::difference(&[bx(-s0 - 26.0, s0 + 26.0, 16.0)], &hop), 4000).into_iter().map(|c| (Purpose::CapEtch, c)));
                        extra.extend([bx(-s0 - 17.0, -s0 - 3.0, 7.0), bx(s0 + 3.0, s0 + 17.0, 7.0)].map(|c| (Purpose::FlipBump, c)));
                    }
                    bridges.push(Bridge { flip, signal: true, pads: [bx(-s0 - 17.0, -s0 - 3.0, 7.0), bx(s0 + 3.0, s0 + 17.0, 7.0)], span: bx(-s0 - 17.0, s0 + 17.0, 6.0), probes: [probe(-s0 - 10.0), probe(s0 + 10.0)], span_um: 2.0 * (s0 + 3.0), at });
                }
            }
        }
    }
    let mut stitch: Vec<([f64; 2], [f64; 2])> = vec![];
    for (l, c) in lines.iter().zip(cuts.iter_mut()) {
        if l.role == Role::Optical {
            let (n, ..) = geom::fillet(&l.points, o.bend_radius);
            extra.push((Purpose::Waveguide, geom::strip(&n, blocks::GUIDE)));
            continue;
        }
        if l.role == Role::Transport {
            channel(d, l, &mut gap, &mut extra, &mut issues);
            continue;
        }
        c.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let net = nets.root(&pn(&l.a));
        for piece in split(&l.points, c, s0) {
            let (n, ..) = geom::fillet(&piece, o.bend_radius);
            metal.push(geom::strip(&n, cw));
            if dist(piece[0], piece[1]) > 1e-6 {
                let m = along(piece[0], piece[1], (dist(piece[0], piece[1]) / 2.0).min(20.0));
                probes.push((net.clone(), up(m)));
            }
        }
        for piece in split(&l.points, c, s0 - 6.0) {
            let (n, ..) = geom::fillet(&piece, o.bend_radius);
            gap.push(geom::strip(&n, cw + 2.0 * cg));
        }
        if l.routed && l.min_radius + 1e-6 < pdk.rules.min_bend_radius {
            issues.push(Issue::new("BEND.R", "error", format!("{}: a bend has radius {:.1} um; the process needs {} um", l.id, l.min_radius, pdk.rules.min_bend_radius), l.points.get(1).copied(), &[&l.id]));
        }
        for s in l.points.windows(2) {
            let len = dist(s[0], s[1]);
            let n = ((len - 160.0) / STITCH).floor();
            if n >= 0.0 {
                let start = (len - n * STITCH) / 2.0;
                let e = [(s[1][0] - s[0][0]) / len, (s[1][1] - s[0][1]) / len];
                stitch.extend((0..=n as usize).map(|k| (along(s[0], s[1], start + k as f64 * STITCH), e)));
            }
        }
    }
    // an unconnected line end stops in an open gap; without it the centre strip would run into ground
    for p in pins.iter().filter(|p| !used.get(p.c.as_str()).is_some_and(|u| u.contains(&p.p))) {
        gap.push(Place { x: p.at[0], y: p.at[1], rot: p.dir }.poly(&geom::rect(0.0, -under, cg, under)));
    }
    lap("strips");
    if o.corner_marks {
        let m = 280.0;
        for (x, y) in [(m, m), (d.die.width - m, m), (m, d.die.height - m), (d.die.width - m, d.die.height - m)] {
            let b = [x - 75.0, y - 75.0, x + 75.0, y + 75.0];
            let hit = |r: &[f64; 4]| r[0] < b[2] && b[0] < r[2] && r[1] < b[3] && b[1] < r[3];
            let near_wire = lines.iter().flat_map(|l| l.points.windows(2)).any(|s| hit(&[s[0][0].min(s[1][0]) - 20.0, s[0][1].min(s[1][1]) - 20.0, s[0][0].max(s[1][0]) + 20.0, s[0][1].max(s[1][1]) + 20.0]));
            if boxes.values().any(hit) || near_wire {
                issues.push(Issue::new("MARK", "warning", "no room for an alignment mark in this corner".into(), Some([x, y]), &[]));
                continue;
            }
            let pl = Place { x, y, rot: 0 };
            gap.push(pl.poly(&geom::rect(-70.0, -70.0, 70.0, 70.0)));
            extra.push((Purpose::Mark, pl.poly(&geom::rect(-50.0, -5.0, 50.0, 5.0))));
            extra.push((Purpose::Mark, pl.poly(&geom::rect(-5.0, -50.0, 5.0, 50.0))));
        }
    }
    if o.ground_bridges {
        let keep = |p: &[f64; 2]| !crossed.iter().any(|c| dist(*c, *p) < 95.0);
        let cand: Vec<Bridge> = stitch.iter().filter(|(p, _)| keep(p)).map(|(at, e)| {
            let bx = |x0: f64, x1: f64, h: f64| -> Contour {
                geom::rect(-h, x0, h, x1).iter().map(|q| geom::pt(at[0] + e[0] * q[0] - e[1] * q[1], at[1] + e[1] * q[0] + e[0] * q[1])).collect()
            };
            let probe = |x: f64| geom::pt(at[0] - e[1] * x, at[1] + e[0] * x);
            let (i, x) = (25.0f64.max(under + 6.0), 14.0);
            Bridge { flip: under_cap([at[0] - i - x, at[1] - i - x]) && under_cap([at[0] + i + x, at[1] + i + x]), signal: false, pads: [bx(-i - x, -i, 10.0), bx(i, i + x, 10.0)], span: bx(-i - x, i + x, 6.0), probes: [probe(-i - x / 2.0), probe(i + x / 2.0)], span_um: 2.0 * i, at: *at }
        }).collect();
        let grown: Vec<Contour> = cand.iter().flat_map(|b| &b.pads).map(|p| { let b = geom::bbox(p.iter()); let g = 4000; vec![P::new(b[0] - g, b[1] - g), P::new(b[2] + g, b[1] - g), P::new(b[2] + g, b[3] + g), P::new(b[0] - g, b[3] + g)] }).collect();
        let hits: Vec<geom::BBox> = geom::intersect(&grown, &gap).iter().map(|s| geom::bbox(s[0].iter())).collect();
        let mut kept: Vec<geom::BBox> = bridges.iter().map(|b| geom::bbox(b.span.iter())).collect();
        for (b, g) in cand.into_iter().zip(grown.chunks(2)) {
            let whole = geom::bbox(g.iter().flatten());
            if g.iter().any(|p| { let q = geom::bbox(p.iter()); hits.iter().any(|h| geom::overlaps(h, &q)) }) || kept.iter().any(|k| geom::overlaps(k, &whole)) {
                continue;
            }
            kept.push(whole);
            if b.flip { extra.extend(b.pads.iter().map(|c| (Purpose::FlipBump, c.clone()))); }
            bridges.push(b);
        }
    }
    if let (Some(f), Some(b)) = (flip, cap) { facing_chip(d, f, b, &lines, &boxes, &gap, &metal, &mut extra, &mut issues); }

    lap("ground bridges");
    // ── overlaps between cells ──
    let ids: Vec<(&String, &[f64; 4])> = boxes.iter().collect();
    let feed = |id: &str| d.component(id).is_some_and(|c| c.kind == Kind::Feedline);
    for i in 0..ids.len() {
        for j in i + 1..ids.len() {
            let (a, b) = (ids[i].1, ids[j].1);
            if !feed(ids[i].0) && !feed(ids[j].0) && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] {
                issues.push(Issue::new("OVERLAP", "error", format!("{} and {} overlap", ids[i].0, ids[j].0), Some([(a[0].max(b[0]) + a[2].min(b[2])) / 2.0, (a[1].max(b[1]) + a[3].min(b[3])) / 2.0]), &[ids[i].0, ids[j].0]));
            }
        }
    }
    for l in &lines {
        if !l.routed {
            issues.push(Issue::new("ROUTE", "error", format!("{}: no free path from {} to {}. Move something out of the way or add waypoints", l.id, pn(&l.a), pn(&l.b)), Some(l.points[0]), &[&l.id]));
        }
    }
    let etch = geom::difference(&gap, &metal);
    lap("etch");
    Ok(Layout { die: [0, 0, geom::nm(d.die.width), geom::nm(d.die.height)], etch, extra, bridges, junctions, probes, pins, boxes, wires: lines, qubits, matrices, cap, resonators, labels, issues, cpw })
}

/// Outline, openings and ground bumps of the chip that lies over the inner part of the die.
#[allow(clippy::too_many_arguments)]
fn facing_chip(d: &Design, f: &chip_core::FlipChip, cap: [f64; 4], lines: &[WireGeo], boxes: &BTreeMap<String, [f64; 4]>, gap: &[Contour], metal: &[Contour], extra: &mut Vec<(Purpose, Contour)>, issues: &mut Vec<Issue>) {
    let square = |x: f64, y: f64, h: f64| -> Contour { geom::rect(x - h, y - h, x + h, y + h).iter().map(|p| geom::pt(p[0], p[1])).collect() };
    for (id, b) in boxes {
        let Some(c) = d.component(id) else { continue };
        let inside = b[0] >= cap[0] && b[1] >= cap[1] && b[2] <= cap[2] && b[3] <= cap[3];
        let outside = b[2] <= cap[0] || b[3] <= cap[1] || b[0] >= cap[2] || b[1] >= cap[3];
        let at = Some([c.x, c.y]);
        if c.kind == Kind::Launchpad && !outside {
            issues.push(Issue::new("FLIP.PAD", "error", format!("{id}: the facing chip covers this bond pad. Make its margin wider or move the pad outwards"), at, &[id]));
        } else if !inside && !outside && c.kind != Kind::Feedline {
            issues.push(Issue::new("FLIP.EDGE", "error", format!("{id}: the edge of the facing chip runs across it. Move it, or change the margin"), at, &[id]));
        } else if matches!(c.kind, Kind::IonTrap | Kind::AtomArray | Kind::Grating | Kind::ControlCpu | Kind::PulseDriver | Kind::Digitizer) && !outside {
            issues.push(Issue::new("FLIP.COVER", "error", format!("{id}: it needs free space above the chip, which the facing chip takes away"), at, &[id]));
        } else if c.kind == Kind::Resonator && !inside {
            issues.push(Issue::new("FLIP.COVER", "warning", format!("{id}: it lies beside the facing chip, but its length is computed for a line under it"), at, &[id]));
        } else if c.kind == Kind::Bump && inside {
            // the signal goes up to a landing on the facing chip, just wide enough for the indium
            let (h, g) = ((param(c, "pad") / 2.0).min(12.0), param(c, "gap").min(8.0));
            extra.extend(geom::for_stream(&geom::difference(&[square(c.x, c.y, h + g)], &[square(c.x, c.y, h)]), 4000).into_iter().map(|p| (Purpose::CapEtch, p)));
            extra.push((Purpose::FlipBump, square(c.x, c.y, 7.0)));
        }
    }
    extra.push((Purpose::CapOutline, geom::rect(cap[0], cap[1], cap[2], cap[3]).iter().map(|p| geom::pt(p[0], p[1])).collect()));
    // ground bumps on a regular grid wherever solid ground lies on both chips
    let (h, clear) = (7.0, 25.0);
    let n = |a: f64, b: f64| ((b - a - 100.0) / f.bump_pitch_um).floor().max(0.0) as usize;
    let (nx, ny) = (n(cap[0], cap[2]), n(cap[1], cap[3]));
    let start = |a: f64, b: f64, n: usize| 0.5 * (a + b) - 0.5 * n as f64 * f.bump_pitch_um;
    let spots: Vec<[f64; 2]> = (0..=ny).flat_map(|j| (0..=nx).map(move |i| [i, j])).map(|[i, j]| [start(cap[0], cap[2], nx) + i as f64 * f.bump_pitch_um, start(cap[1], cap[3], ny) + j as f64 * f.bump_pitch_um]).collect();
    let grown: Vec<Contour> = spots.iter().map(|p| square(p[0], p[1], h + clear)).collect();
    let mut hits: Vec<geom::BBox> = geom::intersect(&grown, gap).iter().chain(&geom::intersect(&grown, metal)).map(|s| geom::bbox(s[0].iter())).collect();
    hits.extend(extra.iter().filter(|e| e.0 != Purpose::CapOutline).map(|e| geom::bbox(e.1.iter())));
    let mut count = 0;
    for (p, g) in spots.iter().zip(&grown) {
        let b = geom::bbox(g.iter());
        // stay off lines whose centre strip belongs to no etched box here
        if hits.iter().any(|h| geom::overlaps(h, &b)) || lines.iter().any(|l| l.points.windows(2).any(|s| p[0] > s[0][0].min(s[1][0]) - 40.0 && p[0] < s[0][0].max(s[1][0]) + 40.0 && p[1] > s[0][1].min(s[1][1]) - 40.0 && p[1] < s[0][1].max(s[1][1]) + 40.0)) { continue; }
        extra.push((Purpose::FlipBump, square(p[0], p[1], h)));
        count += 1;
    }
    if count < 4 { issues.push(Issue::new("FLIP.BUMPS", "error", format!("only {count} ground bumps hold the facing chip; reduce the bump pitch"), Some([0.5 * (cap[0] + cap[2]), 0.5 * (cap[1] + cap[3])]), &[])); }
}

/// What the field solver sees of one part of a design, and the height of the facing chip above it.
pub fn solver_problem(d: &Design, id: &str) -> Result<(cells::FieldProblem, Option<f64>)> {
    let Some(c) = d.component(id) else { return bad(format!("there is no part '{id}'")) };
    let used: BTreeSet<String> = d.wires.iter().flat_map(|w| [&w.a, &w.b]).filter(|p| p.c == id).map(|p| p.p.clone()).collect();
    let f = match c.kind {
        Kind::Shape => shapes::drawing(c, &d.shapes[c.shape.as_ref().expect("validated")], &d.options)?.0.field,
        Kind::Xmon | Kind::Pocket | Kind::Concentric | Kind::Coupler | Kind::Fluxonium | Kind::Capacitor => Some(field_problem(c, &d.options, &used)?),
        _ => None,
    };
    let cover = d.options.flip_chip.as_ref().filter(|f| c.x > f.margin_um && c.y > f.margin_um && c.x < d.die.width - f.margin_um && c.y < d.die.height - f.margin_um).map(|f| f.gap_um);
    f.map(|f| (f, cover)).ok_or_else(|| ChipError::Invalid(format!("{id}: this kind of part has no capacitances to compute")))
}

/// Every pin a component could use, connected or not, in die coordinates. Own shapes need the design: see `pins_of`.
pub fn possible_pins(c: &Component, o: &chip_core::Options) -> Vec<PinGeo> {
    let pl = Place { x: c.x, y: c.y, rot: c.rot };
    let cell = |u: &BTreeSet<String>| match c.kind {
        Kind::Xmon | Kind::Coupler => cells::xmon(c, o, u).map(|x| x.0.pins),
        Kind::Pocket | Kind::Fluxonium => cells::pocket(c, o, u).map(|x| x.0.pins),
        Kind::Concentric => shapes::concentric(c, o, u).map(|x| x.0.pins),
        Kind::Capacitor => Ok(shapes::capacitor(c, o).pins),
        Kind::Resonator | Kind::Shape => Ok(vec![]),
        Kind::Feedline | Kind::Launchpad | Kind::Bump | Kind::JjTest | Kind::Mark => Ok(cells::simple(c, o).pins),
        _ => blocks::block(c, o, u).map(|x| x.pins),
    };
    let one = |n: &str| cell(&[n.to_string()].into()).unwrap_or_default().into_iter().filter(|p| p.name == n).collect::<Vec<_>>();
    cells::entry(c.kind).pins.iter().flat_map(|p| one(p.0)).map(|p| PinGeo { c: c.id.clone(), p: p.name.into(), at: pl.at(p.at), dir: (p.dir + c.rot) % 360 }).collect()
}

/// Every pin of a component of this design, own shapes included.
pub fn pins_of(d: &Design, c: &Component) -> Vec<PinGeo> {
    match c.shape.as_ref().and_then(|s| d.shapes.get(s)) {
        Some(s) => { let pl = Place { x: c.x, y: c.y, rot: c.rot }; s.pins.iter().map(|p| PinGeo { c: c.id.clone(), p: p.p.clone(), at: pl.at([p.x, p.y]), dir: (p.dir + c.rot) % 360 }).collect() }
        None => possible_pins(c, &d.options),
    }
}

/// The part of the field problem that the cell knows, plus an opening beyond each pin so line ends do not touch ground.
pub fn field_problem(c: &Component, o: &chip_core::Options, u: &BTreeSet<String>) -> Result<cells::FieldProblem> {
    let cell = match c.kind {
        Kind::Xmon | Kind::Coupler => cells::xmon(c, o, u)?.0,
        Kind::Concentric => shapes::concentric(c, o, u)?.0,
        Kind::Capacitor => shapes::capacitor(c, o),
        _ => cells::pocket(c, o, u)?.0,
    };
    let mut f = cell.field.unwrap();
    let h = o.cpw_width / 2.0 + o.cpw_gap;
    for p in cell.pins.iter().filter(|p| f.names.iter().any(|n| n == p.name)).collect::<Vec<_>>() {
        let pl = Place { x: p.at[0], y: p.at[1], rot: p.dir };
        let (a, b) = (pl.at([0.0, -h]), pl.at([o.cpw_gap, h]));
        f.etch.push([a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]);
    }
    Ok(f)
}

/// Rail edges of the trap a channel starts from.
fn channel_rails(d: &Design, l: &WireGeo) -> (f64, f64, f64) {
    let h = d.component(&l.a.c).map_or(70.0, |c| param(c, "ion_height_um"));
    let (a, b) = blocks::rf_rails(h);
    (a, b, h)
}
fn channel_box(d: &Design, l: &WireGeo) -> [f64; 4] {
    let g = channel_rails(d, l).1 + 20.0;
    let (a, b) = (l.points[0], l.points[l.points.len() - 1]);
    [a[0].min(b[0]) - g, a[1].min(b[1]) - g, a[0].max(b[0]) + g, a[1].max(b[1]) + g]
}
/// Ion channel between two traps: the RF rails and the centre electrode continue.
fn channel(d: &Design, l: &WireGeo, gap: &mut Vec<Contour>, extra: &mut Vec<(Purpose, Contour)>, issues: &mut Vec<Issue>) {
    let h2 = d.component(&l.b.c).map_or(70.0, |c| param(c, "ion_height_um"));
    let (x1, x2, h) = channel_rails(d, l);
    if l.points.len() != 2 || !l.routed {
        issues.push(Issue::new("ION.PATH", "error", format!("{}: ions need a straight channel. Line the two traps up so that their channel pins face each other", l.id), Some(l.points[0]), &[&l.id]));
        return;
    }
    if (h2 - h).abs() > 0.5 {
        issues.push(Issue::new("ION.PATH", "error", format!("{}: the traps hold their ions at different heights ({h} and {h2} um)", l.id), Some(l.points[0]), &[&l.id]));
    }
    let (a, b) = (l.points[0], l.points[1]);
    let n = dist(a, b);
    let e = [(b[0] - a[0]) / n, (b[1] - a[1]) / n];
    let bx = |v0: f64, v1: f64| -> Contour { geom::rect(0.0, v0, n, v1).iter().map(|q| geom::pt(a[0] + e[0] * q[0] - e[1] * q[1], a[1] + e[1] * q[0] + e[0] * q[1])).collect() };
    gap.push(bx(-x2 - 10.0, x2 + 10.0));
    extra.push((Purpose::Electrode, bx(x1, x2)));
    extra.push((Purpose::Electrode, bx(-x2, -x1)));
    extra.push((Purpose::Electrode, bx(-x1 + 5.0, x1 - 5.0)));
}

fn route_all(d: &Design, pins: &[PinGeo], boxes: &BTreeMap<String, [f64; 4]>, lines: &[WireGeo], cw: f64, cg: f64) -> Vec<WireGeo> {
    let pin = |p: &PinRef| pins.iter().find(|x| x.c == p.c && x.p == p.p).expect("pins of connected cells are drawn");
    let r = d.options.bend_radius;
    let finish = |w: &chip_core::Wire, pts: Vec<[f64; 2]>, routed: bool| {
        let pts = geom::clean(&pts);
        let (_, length, min_radius) = geom::fillet(&pts, r);
        WireGeo { id: w.id.clone(), role: role(d, &w.a, &w.b), a: w.a.clone(), b: w.b.clone(), points: pts, length, min_radius, routed }
    };
    let mut out: Vec<Option<WireGeo>> = d.wires.iter().map(|w| {
        let (a, b) = (pin(&w.a), pin(&w.b));
        let straight = |v: [f64; 2], dir: i32| { let u = [(dir as f64).to_radians().cos(), (dir as f64).to_radians().sin()]; let l = v[0].hypot(v[1]); l > 0.0 && (v[0] * u[0] + v[1] * u[1]) / l > 0.99999 };
        if !w.path.is_empty() {
            let pts: Vec<[f64; 2]> = std::iter::once(a.at).chain(w.path.iter().copied()).chain([b.at]).collect();
            return Some(finish(w, pts, true));
        }
        let v = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
        (straight(v, a.dir) && straight([-v[0], -v[1]], b.dir) && !boxes.iter().any(|(id, x)| *id != w.a.c && *id != w.b.c && !lines.iter().any(|l| l.id == *id)
            && x[0] < a.at[0].max(b.at[0]) && a.at[0].min(b.at[0]) < x[2] && x[1] < a.at[1].max(b.at[1]) && a.at[1].min(b.at[1]) < x[3])).then(|| finish(w, vec![a.at, b.at], true))
    }).collect();
    // metal and light are on different levels, so each only has to keep clear of its own kind
    let (mut segs, mut light): (Vec<route::Segment>, Vec<route::Segment>) = (vec![], vec![]);
    let push = |s: &mut Vec<route::Segment>, l: &WireGeo| s.extend(l.points.windows(2).map(|p| route::Segment { a: p[0], b: p[1] }));
    lines.iter().chain(out.iter().flatten()).for_each(|l| match l.role { Role::Optical => push(&mut light, l), Role::Transport => {} _ => push(&mut segs, l) });
    let mut blocks: Vec<[f64; 4]> = boxes.iter().filter(|(id, _)| !lines.iter().any(|l| l.id == **id)).map(|(_, b)| *b).collect();
    blocks.extend(out.iter().flatten().filter(|l| l.role == Role::Transport).map(|l| channel_box(d, l)));
    let half = cw / 2.0 + cg;
    let mut todo: Vec<usize> = (0..out.len()).filter(|i| out[*i].is_none()).collect();
    todo.sort_by(|&i, &j| { let l = |k: usize| dist(pin(&d.wires[k].a).at, pin(&d.wires[k].b).at); l(i).total_cmp(&l(j)) });
    for i in todo {
        let w = &d.wires[i];
        let (a, b) = (pin(&w.a), pin(&w.b));
        let optical = role(d, &w.a, &w.b) == Role::Optical;
        let half = if optical { blocks::GUIDE / 2.0 } else { half };
        let segs = if optical { &mut light } else { &mut segs };
        let world = if optical { route::World { die: [0.0, 0.0, d.die.width, d.die.height], blocks: &blocks, wires: segs, clear: half + 5.0, near: 10.0, cross: r + 5.0, stub: r + 5.0 } } else { route::World { die: [0.0, 0.0, d.die.width, d.die.height], blocks: &blocks, wires: segs, clear: half + 10.0, near: 2.0 * half + 12.0, cross: half + CROSS_MARGIN + 34.0 + r, stub: r + 10.0 } };
        let g = match route::route(&world, a.at, a.dir, b.at, b.dir) {
            Some(p) => finish(w, p, true),
            None => finish(w, vec![a.at, b.at], false),
        };
        push(segs, &g);
        out[i] = Some(g);
    }
    out.into_iter().flatten().collect()
}

/// Rows of flux-trapping holes: (x, y, count) in nm for holes of `size` at `pitch`, clear of all other geometry.
pub fn flux_holes(l: &Layout, pitch: i32, clear: i32) -> Vec<(P, u16)> {
    let (nx, ny) = (((l.die[2] - 1) / pitch) as usize, ((l.die[3] - 1) / pitch) as usize);
    let mut block = vec![false; (nx + 1) * (ny + 1)];
    let at = |i: usize| (i as i32) * pitch + pitch / 2;
    let mut mark = |b: geom::BBox| {
        let r = |v: i32, n: usize| (((v - pitch / 2) as f64 / pitch as f64).max(0.0), n);
        let (i0, _) = r(b[0] - clear, nx);
        let (j0, _) = r(b[1] - clear, ny);
        for j in j0.ceil() as usize..=ny {
            if at(j) > b[3] + clear { break; }
            for i in i0.ceil() as usize..=nx {
                if at(i) > b[2] + clear { break; }
                block[j * (nx + 1) + i] = true;
            }
        }
    };
    for s in &l.etch {
        for c in s {
            for k in 0..c.len() {
                let (a, b) = (c[k], c[(k + 1) % c.len()]);
                let n = (((b.x - a.x).abs().max((b.y - a.y).abs())) / (pitch / 4)).max(1);
                for m in 0..n {
                    let f = |p: i32, q: i32, m: i32| (p as i64 + (q as i64 - p as i64) * m as i64 / n as i64) as i32;
                    let (p, q) = (P::new(f(a.x, b.x, m), f(a.y, b.y, m)), P::new(f(a.x, b.x, m + 1), f(a.y, b.y, m + 1)));
                    mark(geom::bbox([p, q].iter()));
                }
            }
        }
    }
    for b in &l.bridges {
        mark(geom::bbox(b.span.iter().chain(b.pads.iter().flatten())));
    }
    for (_, c) in &l.extra {
        mark(geom::bbox(c.iter()));
    }
    // anything enclosed by an etch outline (qubit islands, pads) stays solid
    for s in &l.etch {
        for h in &s[1..] {
            let hb = geom::bbox(h.iter());
            // a hole that spans most of the die is ground enclosed by wiring, not an island
            if (hb[2] - hb[0]) as i64 * (hb[3] - hb[1]) as i64 > 4_000_000_000_000 { continue; }
            let solid = vec![h.clone()];
            for j in (hb[1] / pitch).max(0) as usize..=((hb[3] / pitch).max(0) as usize).min(ny) {
                for i in (hb[0] / pitch).max(0) as usize..=((hb[2] / pitch).max(0) as usize).min(nx) {
                    if geom::contains(&solid, P::new(at(i), at(j))) { block[j * (nx + 1) + i] = true; }
                }
            }
        }
    }
    let edge = 200_000;
    let mut rows = vec![];
    for j in 0..=ny {
        let mut i = 0;
        while i <= nx {
            let ok = |i: usize| !block[j * (nx + 1) + i] && at(i) > edge && at(i) < l.die[2] - edge && at(j) > edge && at(j) < l.die[3] - edge;
            if !ok(i) { i += 1; continue; }
            let s = i;
            while i <= nx && ok(i) && i - s < 30_000 { i += 1; }
            rows.push((P::new(at(s), at(j)), (i - s) as u16));
        }
    }
    rows
}