//! Mask data and release packages. A package can always be rebuilt byte for byte from the design and process inside it.
use crate::Analysis;
use chip_core::{bad, sha256, ChipError, Design, Kind, Pdk, Purpose, Result};
use chip_layout::gds::{self, GdsCell};
use chip_layout::geom::{self, Contour, Rule, P};
use chip_layout::{Layout, Role};
use chip_verify::Report;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

const HOLE_PITCH: i32 = 50_000;
const HOLE: i32 = 5_000;
const HOLE_CLEAR: i32 = 15_000;
const MAX_VERTICES: usize = 4000;

fn on_layer(l: &Layout, p: Purpose) -> Vec<Contour> {
    let mut v: Vec<Contour> = l.extra.iter().filter(|x| x.0 == p).map(|x| x.1.clone()).collect();
    match p {
        Purpose::BaseEtch => v = geom::for_stream(&l.etch, MAX_VERTICES),
        Purpose::Die => v.push(vec![P::new(l.die[0], l.die[1]), P::new(l.die[2], l.die[1]), P::new(l.die[2], l.die[3]), P::new(l.die[0], l.die[3])]),
        Purpose::BridgePad => v.extend(l.bridges.iter().filter(|b| !b.flip).flat_map(|b| b.pads.iter().cloned())),
        Purpose::BridgeSpan => v.extend(l.bridges.iter().filter(|b| !b.flip).map(|b| b.span.clone())),
        _ => {}
    }
    v
}
const DRAWN: [Purpose; 9] = [Purpose::Die, Purpose::BaseEtch, Purpose::JjBottom, Purpose::JjTop, Purpose::BridgePad, Purpose::BridgeSpan, Purpose::BumpPad, Purpose::Mark, Purpose::LvsCut];

/// Drawn layers that this process has.
fn drawn(pdk: &Pdk) -> Vec<Purpose> {
    DRAWN.into_iter().chain(Purpose::OPTIONAL).filter(|p| pdk.find_layer(*p).is_some()).collect()
}
fn holes(d: &Design, l: &Layout) -> Vec<(P, u16)> {
    if d.options.flux_holes { chip_layout::flux_holes(l, HOLE_PITCH, HOLE_CLEAR) } else { vec![] }
}
pub fn write_gds(d: &Design, pdk: &Pdk, l: &Layout) -> Vec<u8> {
    let mut top = GdsCell { name: top_name(d), ..Default::default() };
    for p in drawn(pdk) {
        let y = pdk.layer(p);
        top.polygons.extend(on_layer(l, p).into_iter().map(|c| (y.layer, y.datatype, c)));
    }
    let y = pdk.layer(Purpose::Label);
    top.texts = l.labels.iter().map(|(s, p)| (y.layer, y.datatype, *p, s.clone())).collect();
    let y = pdk.layer(Purpose::FluxHole);
    let h = HOLE / 2;
    let hole = GdsCell { name: "FLUX_HOLE".into(), polygons: vec![(y.layer, y.datatype, vec![P::new(-h, -h), P::new(h, -h), P::new(h, h), P::new(-h, h)])], ..Default::default() };
    top.rows = holes(d, l).into_iter().map(|(p, n)| ("FLUX_HOLE".to_string(), p, n, HOLE_PITCH)).collect();
    let cells = if top.rows.is_empty() { vec![top] } else { vec![hole, top] };
    gds::write("SANSQRIT", &cells)
}
pub fn top_name(d: &Design) -> String {
    d.project_id.to_uppercase().replace('-', "_").chars().take(32).collect()
}

/// Read the stream back and compare every layer with the geometry it came from. Returns the mismatches.
pub fn readback(d: &Design, pdk: &Pdk, l: &Layout, data: &[u8]) -> std::result::Result<Vec<String>, String> {
    let s = gds::read(data)?;
    let mut out = vec![];
    if (s.dbu_m - 1e-9).abs() > 1e-15 { out.push(format!("database unit is {} m", s.dbu_m)); }
    for p in drawn(pdk) {
        let y = pdk.layer(p);
        let empty = vec![];
        let got = s.layers.get(&(y.layer, y.datatype)).unwrap_or(&empty);
        let want = if p == Purpose::BaseEtch { l.etch.clone() } else { geom::union(&on_layer(l, p)) };
        let x: f64 = geom::shapes_op(&geom::union(got), &want, Rule::Xor).iter().map(geom::shape_area_um2).sum();
        // cutting an arc for the stream snaps new points to the 1 nm grid, which tilts the edge there; anything beyond that is a real difference
        let slanted = want.iter().flatten().flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()]))).filter(|(a, b)| a.x != b.x && a.y != b.y).map(|(a, b)| (a.x as f64 - b.x as f64).hypot(a.y as f64 - b.y as f64) / 1000.0).fold(0.0, f64::max);
        let limit = 1e-3 * got.len() as f64 * (slanted / 2.0).max(1.0);
        if x > limit { out.push(format!("{}: {x:.4} um2 differs", y.name)); }
    }
    let y = pdk.layer(Purpose::FluxHole);
    let (got, want) = (s.layers.get(&(y.layer, y.datatype)).map_or(0, |v| v.len()), holes(d, l).iter().map(|r| r.1 as usize).sum::<usize>());
    if got != want { out.push(format!("{}: {got} holes, expected {want}", y.name)); }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
pub struct WaferMap {
    pub diameter_mm: f64,
    pub usable_mm: f64,
    pub die_mm: [f64; 2],
    pub step_mm: [f64; 2],
    /// Lower left corner of each die, wafer centre at (0,0), mm.
    pub sites: Vec<[f64; 2]>,
}
/// Best of four centrings of a regular grid, counting only dies that lie fully inside the usable radius.
pub fn wafer_map(d: &Design, pdk: &Pdk) -> WaferMap {
    let (w, h, s) = (d.die.width / 1e3, d.die.height / 1e3, pdk.wafer.street_um / 1e3);
    let r = pdk.wafer.diameter_mm / 2.0 - pdk.wafer.edge_exclusion_mm;
    let (px, py) = (w + s, h + s);
    let mut best = vec![];
    for (ox, oy) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
        let (nx, ny) = ((r / px).ceil() as i32 + 1, (r / py).ceil() as i32 + 1);
        let mut v = vec![];
        for j in -ny..=ny {
            for i in -nx..=nx {
                let (x, y) = ((i as f64 + ox) * px - w / 2.0, (j as f64 + oy) * py - h / 2.0);
                if [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].iter().all(|c| c.0.hypot(c.1) <= r) { v.push([x, y]); }
            }
        }
        if v.len() > best.len() { best = v; }
    }
    WaferMap { diameter_mm: pdk.wafer.diameter_mm, usable_mm: 2.0 * r, die_mm: [w, h], step_mm: [px, py], sites: best }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Review,
    SubmissionApproved,
    FoundryAccepted,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub stage: Stage,
    #[serde(default)]
    pub run_id: String,
    /// SHA-256 of the foundry rule deck that signed off this layout.
    #[serde(default)]
    pub deck_digest: String,
    #[serde(default)]
    pub approval_reference: String,
    #[serde(default)]
    pub foundry_receipt_reference: String,
}
impl Request {
    pub fn review() -> Request {
        Request { stage: Stage::Review, run_id: String::new(), deck_digest: String::new(), approval_reference: String::new(), foundry_receipt_reference: String::new() }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Gate {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}
/// Everything that must hold before a package may leave review. The same list is shown in the interface.
pub fn gates(d: &Design, pdk: &Pdk, r: &Report, back: &[String], q: &Request) -> Vec<Gate> {
    let hex = |s: &str| s.len() == 64 && s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    let auth = pdk.authorization.as_ref();
    let mut v = vec![
        Gate { name: "Design uses this process revision", ok: d.process.id == pdk.id && d.process.revision == pdk.revision, detail: format!("{} revision {}", pdk.id, pdk.revision) },
        Gate { name: "Mask file reads back identical", ok: back.is_empty(), detail: if back.is_empty() { "every layer matches the drawn geometry".into() } else { back.join("; ") } },
        Gate { name: "No rule or connection errors", ok: r.errors == 0, detail: format!("{} errors, {} warnings", r.errors, r.warnings) },
        Gate { name: "Foundry-authorized process", ok: auth.is_some() && pdk.kind == chip_core::PdkKind::Authorized, detail: match auth { Some(a) => format!("{}, agreement {}", a.foundry, a.agreement_reference), None => "this is a demonstration process that no foundry has approved".into() } },
        Gate { name: "Foundry rule deck digest", ok: hex(&q.deck_digest) && auth.is_some_and(|a| a.deck_sha256 == q.deck_digest), detail: "must equal the digest recorded in the process file".into() },
        Gate { name: "Run ID", ok: !q.run_id.trim().is_empty(), detail: "from the foundry's shuttle or lot booking".into() },
        Gate { name: "Approval reference", ok: !q.approval_reference.trim().is_empty(), detail: "who approved the submission, and where that is recorded".into() },
    ];
    if q.stage == Stage::FoundryAccepted {
        v.push(Gate { name: "Foundry receipt", ok: !q.foundry_receipt_reference.trim().is_empty(), detail: "reference on the foundry's acceptance".into() });
    }
    v
}

pub struct Package {
    pub zip: Vec<u8>,
    pub manifest: Value,
    pub files: Vec<(String, usize)>,
}

fn csv(rows: Vec<Vec<String>>) -> Vec<u8> {
    let q = |s: &String| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
    rows.iter().map(|r| r.iter().map(q).collect::<Vec<_>>().join(",") + "\n").collect::<String>().into_bytes()
}
macro_rules! row { ($($x:expr),* $(,)?) => { vec![$($x.to_string()),*] }; }

/// KLayout layer properties.
pub fn lyp(pdk: &Pdk) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<layer-properties>\n");
    for l in &pdk.layers {
        s += &format!(" <properties>\n  <frame-color>{0}</frame-color>\n  <fill-color>{0}</fill-color>\n  <dither-pattern>{1}</dither-pattern>\n  <visible>{2}</visible>\n  <name>{3}</name>\n  <source>{4}/{5}@1</source>\n </properties>\n",
            l.color, if l.purpose == Purpose::BaseEtch { "I5" } else { "I9" }, l.purpose != Purpose::LvsCut, l.name, l.layer, l.datatype);
    }
    s + "</layer-properties>\n"
}
pub fn touchstone(f: &crate::analysis::Feed) -> String {
    let mut s = format!("! {} with resonators {}\n! Lossy notch model. S11 = S21 - 1 neglects the spacing between resonators.\n# HZ S RI R 50\n", f.id, f.resonators.join(" "));
    for x in &f.f_hz {
        let (a, b) = chip_physics::system::s21(&f.notches, *x);
        s += &format!("{x:.0} {:.8} {:.8} {a:.8} {b:.8} {a:.8} {b:.8} {:.8} {:.8}\n", a - 1.0, b, a - 1.0, b);
    }
    s
}
/// Junction list: every drawn junction with the resistance to expect at room temperature.
fn junction_table(pdk: &Pdk, l: &Layout) -> Vec<Vec<String>> {
    let gap = chip_layout::jj_gap(pdk);
    let mut t = vec![row!["component", "x_um", "y_um", "side_nm", "area_um2", "ic_na", "rn_ohm", "net_a", "net_b", "in_series"]];
    for j in &l.junctions {
        let area = j.side_um * j.side_um;
        let ic = area * pdk.stack.jc_ua_um2 * 1e-6;
        let net = |s: &String| if s.is_empty() { "ground".to_string() } else { s.clone() };
        t.push(row![j.component, format!("{:.3}", j.at[0]), format!("{:.3}", j.at[1]), format!("{:.1}", j.side_um * 1e3), format!("{area:.5}"), format!("{:.3}", ic * 1e9), format!("{:.0}", chip_physics::qubit::rn(ic, gap) * j.count as f64), net(&j.nets[0]), net(&j.nets[1]), j.count]);
    }
    t
}
fn pad_table(d: &Design, l: &Layout) -> Vec<Vec<String>> {
    let mut t = vec![row!["pad", "type", "x_um", "y_um", "rotation", "signal", "connects_to"]];
    for c in d.components.iter().filter(|c| matches!(c.kind, Kind::Launchpad | Kind::Bump)) {
        let w = l.wires.iter().find(|w| w.a.c == c.id || w.b.c == c.id);
        let far = w.map(|w| if w.a.c == c.id { &w.b } else { &w.a });
        let role = w.map_or("open", |w| match w.role { Role::Feedline => "readout", Role::Drive => "xy_drive", Role::Flux => "flux", _ => "other" });
        t.push(row![c.id, if c.kind == Kind::Bump { "bump" } else { "wire_bond" }, format!("{:.3}", c.x), format!("{:.3}", c.y), c.rot, role, far.map_or(String::new(), |p| format!("{}.{}", p.c, p.p))]);
    }
    t
}
/// Compact description for circuit simulators.
pub fn device_profile(d: &Design, a: &Analysis) -> Value {
    json!({
        "format": "sansqrit-device-profile", "version": 1, "name": d.name, "source": "predicted from layout, not measured",
        "qubits": a.qubits.iter().map(|q| json!({
            "id": q.id, "frequency_hz": q.f01_hz, "anharmonicity_hz": q.alpha_hz, "t1_s": q.t1_s, "t2_s": q.t2_s, "excited_population": q.excited_population,
            "single_qubit_gate_error": q.gate_error, "single_qubit_gate_time_s": crate::analysis::GATE_TIME, "readout_error": q.readout.as_ref().map(|r| r.error), "readout_time_s": crate::analysis::READOUT_TIME,
        })).collect::<Vec<_>>(),
        "couplings": a.couplings.iter().map(|c| json!({ "qubits": [c.a, c.b], "j_hz": c.j_hz, "zz_hz": c.zz_hz })).collect::<Vec<_>>(),
        "tunable_couplers": a.couplers.iter().map(|c| json!({ "id": c.id, "qubits": c.qubits, "off_flux": c.off_flux, "off_hz": c.off_hz, "on_flux": c.on_flux, "on_hz": c.on_hz })).collect::<Vec<_>>(),
        "other_devices": a.devices,
    })
}
fn traveler(d: &Design, pdk: &Pdk, l: &Layout, r: &Report, w: &WaferMap, stage: Stage) -> String {
    let mut s = format!("# Process traveler: {}\n\nStage: {}\nProcess: {} revision {} ({})\nDie: {} x {} um, {} dies on a {} mm wafer\n\n", d.name, serde_json::to_value(stage).unwrap().as_str().unwrap(), pdk.id, pdk.revision,
        if pdk.kind == chip_core::PdkKind::Synthetic { "demonstration, not approved by a foundry" } else { "authorized" }, d.die.width, d.die.height, w.sites.len(), pdk.wafer.diameter_mm);
    s += "| Step | Name | Work | Mask layers | Done / date / initials |\n|---|---|---|---|---|\n";
    for (i, p) in pdk.steps.iter().enumerate() {
        let y: Vec<String> = p.layers.iter().map(|x| { let y = pdk.layer(*x); format!("{} ({}/{}, {})", y.name, y.layer, y.datatype, y.polarity) }).collect();
        s += &format!("| {} | {} | {} | {} | |\n", i + 1, p.name, p.detail, y.join(", "));
    }
    s += &format!("\n## What to expect\n\n- {} junctions; room-temperature resistances are in junctions.csv\n- {} signal crossovers and {} ground bridges\n- {:.2} % of the base metal is etched away\n- Rule check at release: {} errors, {} warnings\n", l.junctions.len(), r.crossovers, r.ground_bridges, r.etched_fraction * 100.0, r.errors, r.warnings);
    s
}

/// Files in one archive, in the given order and without times, so that equal files give an equal archive.
pub fn zip_of(files: &[(String, &[u8])]) -> Result<Vec<u8>> {
    let io = |e: &dyn std::fmt::Display| ChipError::Invalid(format!("zip: {e}"));
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in files {
        z.start_file(name.as_str(), opt).map_err(|e| io(&e))?;
        z.write_all(data).map_err(|e| io(&e))?;
    }
    Ok(z.finish().map_err(|e| io(&e))?.into_inner())
}
pub fn package(d: &Design, pdk: &Pdk, l: &Layout, r: &Report, a: &Analysis, q: &Request) -> Result<Package> {
    let stream = write_gds(d, pdk, l);
    let back = readback(d, pdk, l, &stream).map_err(ChipError::Invalid)?;
    let g = gates(d, pdk, r, &back, q);
    if !g[0].ok || !g[1].ok {
        return bad(format!("cannot export: {}", g.iter().take(2).filter(|x| !x.ok).map(|x| x.detail.clone()).collect::<Vec<_>>().join("; ")));
    }
    if q.stage != Stage::Review {
        let open: Vec<&str> = g.iter().filter(|x| !x.ok).map(|x| x.name).collect();
        if !open.is_empty() {
            return bad(format!("this release stage needs: {}", open.join(", ")));
        }
    }
    let w = wafer_map(d, pdk);
    let pretty = |v: &dyn erased::Ser| v.pretty();
    let mut nets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for x in &l.wires {
        nets.entry(x.id.clone()).or_default().extend([format!("{}.{}", x.a.c, x.a.p), format!("{}.{}", x.b.c, x.b.p)]);
    }
    let mut files: Vec<(String, &'static str, Vec<u8>)> = vec![
        ("layout.gds".into(), "layout_stream", stream),
        ("design.json".into(), "design_contract", pretty(d)),
        ("chip.sqc".into(), "design_contract", chip_core::sqc::Sqc::new(d.clone(), Some(pdk.clone()), None).to_text().into_bytes()),
        ("process.json".into(), "design_contract", pretty(pdk)),
        ("netlist.json".into(), "design_contract", pretty(&json!({ "wires": nets, "wire_lengths_um": l.wires.iter().map(|w| (w.id.clone(), (w.length * 1e3).round() / 1e3)).collect::<BTreeMap<_, _>>() }))),
        ("circuit.cir".into(), "design_contract", crate::circuit::spice(d, &crate::circuit::circuit(l)).into_bytes()),
        ("layers.lyp".into(), "design_contract", lyp(pdk).into_bytes()),
        ("layer_map.csv".into(), "design_contract", csv(std::iter::once(row!["name", "layer", "datatype", "polarity", "goes_to_mask", "purpose"]).chain(pdk.layers.iter().map(|y| row![y.name, y.layer, y.datatype, y.polarity, y.mask, serde_json::to_value(y.purpose).unwrap().as_str().unwrap()])).collect())),
        ("pads.csv".into(), "design_contract", csv(pad_table(d, l))),
        ("junctions.csv".into(), "design_contract", csv(junction_table(pdk, l))),
        ("wafer_map.csv".into(), "design_contract", csv(std::iter::once(row!["die", "x_mm", "y_mm"]).chain(w.sites.iter().enumerate().map(|(i, s)| row![i + 1, format!("{:.4}", s[0]), format!("{:.4}", s[1])])).collect())),
        ("traveler.md".into(), "design_contract", traveler(d, pdk, l, r, &w, q.stage).into_bytes()),
        ("reports/rules_and_connections.json".into(), "verification_report", pretty(r)),
        ("reports/device_analysis.json".into(), "verification_report", pretty(a)),
        ("reports/release_gates.json".into(), "verification_report", pretty(&g)),
        ("device_profile.json".into(), "verification_report", pretty(&device_profile(d, a))),
    ];
    for f in &a.feeds {
        files.push((format!("sparameters/{}.s2p", f.id), "verification_report", touchstone(f).into_bytes()));
    }
    let mut m = json!({
        "schema_version": "0.1.0", "project_id": d.project_id, "revision": &d.digest()[..16],
        "process": { "id": pdk.id, "revision": pdk.revision, "kind": pdk.kind }, "stage": q.stage,
        "artifacts": files.iter().map(|f| json!({ "path": f.0, "sha256": sha256(&f.2), "role": f.1 })).collect::<Vec<_>>(),
    });
    if q.stage != Stage::Review {
        m["run_id"] = json!(q.run_id.trim());
        m["deck_digest"] = json!(q.deck_digest);
        m["approval_reference"] = json!(q.approval_reference.trim());
        if q.stage == Stage::FoundryAccepted { m["foundry_receipt_reference"] = json!(q.foundry_receipt_reference.trim()); }
    }
    let head = pretty(&m);
    let zip = zip_of(&std::iter::once(("manifest.json".to_string(), head.as_slice())).chain(files.iter().map(|f| (f.0.clone(), f.2.as_slice()))).collect::<Vec<_>>())?;
    Ok(Package { zip, manifest: m, files: files.iter().map(|f| (f.0.clone(), f.2.len())).collect() })
}
mod erased {
    pub trait Ser { fn pretty(&self) -> Vec<u8>; }
    impl<T: serde::Serialize> Ser for T {
        fn pretty(&self) -> Vec<u8> { serde_json::to_vec_pretty(self).expect("plain data serialises") }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageCheck {
    pub ok: bool,
    pub stage: String,
    pub project: String,
    pub files: usize,
    pub problems: Vec<String>,
    /// The mask file was generated again from design.json and process.json and compared byte for byte.
    pub rebuilt_identical: Option<bool>,
}
/// Check a package: digests, missing or added files, and (optionally) that its layout follows from its design.
pub fn check_package(data: &[u8], rebuild: bool) -> std::result::Result<PackageCheck, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| format!("not a zip file: {e}"))?;
    if z.len() > 2000 { return Err("too many files".into()); }
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut left: u64 = 1 << 30;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.to_string();
        let mut v = vec![];
        f.take(left + 1).read_to_end(&mut v).map_err(|e| e.to_string())?;
        left = left.checked_sub(v.len() as u64).ok_or("package expands to more than 1 GB")?;
        if files.insert(name.clone(), v).is_some() { return Err(format!("{name} appears twice")); }
    }
    let m: Value = serde_json::from_slice(files.get("manifest.json").ok_or("no manifest.json")?).map_err(|e| format!("manifest: {e}"))?;
    let (mut problems, mut listed) = (vec![], BTreeSet::from(["manifest.json".to_string()]));
    for a in m["artifacts"].as_array().ok_or("manifest has no artifacts")? {
        let (p, s) = (a["path"].as_str().unwrap_or(""), a["sha256"].as_str().unwrap_or(""));
        listed.insert(p.into());
        match files.get(p) {
            None => problems.push(format!("{p} is missing")),
            Some(v) if sha256(v) != s => problems.push(format!("{p} was changed after release")),
            _ => {}
        }
    }
    problems.extend(files.keys().filter(|k| !listed.contains(*k)).map(|k| format!("{k} is not in the manifest")));
    let stage = m["stage"].as_str().unwrap_or("").to_string();
    if m["process"]["kind"] == "synthetic" && stage != "review" { problems.push("a demonstration process cannot be past review".into()); }
    let mut rebuilt = None;
    if rebuild && problems.is_empty() {
        let text = |n: &str| files.get(n).map(|v| String::from_utf8_lossy(v).to_string()).ok_or(format!("{n} is missing"));
        let d = Design::from_json(&text("design.json")?).map_err(|e| e.to_string())?;
        let p = Pdk::from_json(&text("process.json")?).map_err(|e| e.to_string())?;
        let l = chip_layout::elaborate(&d, &p).map_err(|e| e.to_string())?;
        let same = Some(&write_gds(&d, &p, &l)) == files.get("layout.gds");
        if !same { problems.push("layout.gds does not follow from design.json with this version of the program".into()); }
        rebuilt = Some(same);
    }
    Ok(PackageCheck { ok: problems.is_empty(), stage, project: m["project_id"].as_str().unwrap_or("").into(), files: files.len(), problems, rebuilt_identical: rebuilt })
}