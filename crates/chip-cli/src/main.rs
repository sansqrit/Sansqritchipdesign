//! Command line and local web interface.
mod server;

use chip_core::sqc::Sqc;
use chip_core::{Design, Pdk};
use chip_engine::release::{self, Request, Stage};
use chip_engine::{arrange, catalogue, circuit, emulator, palace, store::Store, templates};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "sansqrit-chip", version, about = "Design quantum chips of any kind, emulate them and prepare them for fabrication")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Clone, Copy, ValueEnum)]
enum Shape { Chain, Grid, HeavySquare, HeavyHex }
#[derive(Clone, Copy, ValueEnum)]
enum StageArg { Review, SubmissionApproved, FoundryAccepted }

#[derive(Subcommand)]
enum Cmd {
    /// Start the drag-and-drop designer in the browser
    Serve {
        #[arg(long, default_value_t = 8787)]
        port: u16,
        /// Folder that holds the projects
        #[arg(long, default_value = "projects")]
        data: PathBuf,
        /// Read the interface from this folder instead of the built-in copy (for development)
        #[arg(long)]
        ui: Option<PathBuf>,
        /// Also open the browser. If the program already runs on this port, only open the browser
        #[arg(long)]
        open: bool,
    },
    /// Write a complete starting design
    New {
        out: PathBuf,
        #[arg(long, value_enum, default_value = "grid")]
        shape: Shape,
        #[arg(long, short = 'n', default_value_t = 9)]
        qubits: usize,
        /// Flux-tunable qubits with a flux line each
        #[arg(long)]
        tunable: bool,
        #[arg(long)]
        name: Option<String>,
    },
    /// Build the layout and run all rule and connection checks
    Check { design: PathBuf, #[arg(long)] process: Option<PathBuf>, #[arg(long)] json: bool },
    /// Predict frequencies, couplings, lifetimes, collisions and cooling load
    Analyze { design: PathBuf, #[arg(long)] process: Option<PathBuf>, #[arg(long)] json: bool },
    /// Write a release package (zip) with mask data and reports
    Export {
        design: PathBuf,
        out: PathBuf,
        #[arg(long)]
        process: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "review")]
        stage: StageArg,
        #[arg(long, default_value = "")]
        run_id: String,
        #[arg(long, default_value = "")]
        deck_digest: String,
        #[arg(long, default_value = "")]
        approval: String,
        #[arg(long, default_value = "")]
        receipt: String,
    },
    /// Check the digests in a package and rebuild its layout from the design inside
    VerifyPackage { package: PathBuf },
    /// Run an OpenQASM program on the chip with its predicted noise
    Emulate {
        design: PathBuf,
        /// Program file, or the name of a built-in program such as bell or ghz
        #[arg(default_value = "bell")]
        program: String,
        #[arg(long, default_value_t = 1000)]
        shots: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Temperature in kelvin instead of the one in the design
        #[arg(long)]
        temperature: Option<f64>,
        #[arg(long)]
        json: bool,
    },
    /// Arrange qubits for an OpenQASM program, so that it needs few swaps, and write the design
    Arrange {
        program: PathBuf,
        out: PathBuf,
        /// Flux-tunable qubits with a flux line each
        #[arg(long)]
        tunable: bool,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show the chip as an electrical circuit, or write it as a SPICE netlist
    Circuit { design: PathBuf, #[arg(long)] process: Option<PathBuf>, #[arg(long)] json: bool, /// Write a SPICE netlist to this file
        #[arg(long)] spice: Option<PathBuf> },
    /// Export one part for the finite-element solver Palace (mesh, configuration and a note, zip)
    Palace { design: PathBuf, part: String, out: PathBuf, #[arg(long)] process: Option<PathBuf>, /// Size of the smallest mesh cells, um
        #[arg(long, default_value_t = 3.0)] cell: f64 },
    /// Place a shape from a GDSII file on a design. Without --layer: list the cells and layers of the file
    Shape {
        gds: PathBuf,
        design: Option<PathBuf>,
        out: Option<PathBuf>,
        #[arg(long)]
        layer: Option<i16>,
        #[arg(long, default_value_t = 0)]
        datatype: i16,
        #[arg(long)]
        cell: Option<String>,
        /// The layer shows the metal that stays; the default is the metal that is removed
        #[arg(long)]
        metal: bool,
        /// Name of the new part
        #[arg(long, default_value = "S1")]
        id: String,
        /// Centre on the chip, um
        #[arg(long, allow_negative_numbers = true)]
        x: Option<f64>,
        #[arg(long, allow_negative_numbers = true)]
        y: Option<f64>,
    },
    /// List the real-world examples, or write one (or all) as .sqc
    Examples { id: Option<String>, #[arg(long, default_value = ".")] out: PathBuf },
    /// Convert between .sqc and a bare design (.json); the ending of the output decides
    Convert { input: PathBuf, output: PathBuf },
    /// List every component with its parameters, limits and pins
    Library {
        #[arg(long)]
        json: bool,
        /// Print the JSON Schema of .sqc files instead
        #[arg(long)]
        schema: bool,
    },
    /// Check a process file and print its digest
    Process { file: PathBuf },
}

type Res<T> = Result<T, String>;
fn read(p: &Path) -> Res<String> {
    std::fs::read_to_string(p).map(|s| s.trim_start_matches('\u{feff}').to_string()).map_err(|e| format!("{}: {e}", p.display()))
}
/// The process comes from the command line, the file itself or the ones that ship with the program, in this order.
fn with_process(f: Sqc, process: &Option<PathBuf>) -> Res<(Design, Pdk)> {
    let d = f.design;
    let p = match process {
        Some(x) => Pdk::from_json(&read(x)?).map_err(|e| e.to_string())?,
        None => f.process.or_else(|| Pdk::bundled().into_iter().find(|p| p.id == d.process.id && p.revision == d.process.revision)).ok_or_else(|| format!("process {} revision {} is not part of this program; name its file with --process", d.process.id, d.process.revision))?,
    };
    Ok((d, p))
}
/// A project name made from the file name.
fn project_id(out: &Path) -> String {
    let s: String = out.file_stem().and_then(|s| s.to_str()).unwrap_or("chip").chars().take(60).map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-');
    if s.is_empty() { "chip".into() } else { s.into() }
}
fn save_design(out: &Path, f: Sqc) -> Res<()> {
    if out.exists() { return Err(format!("{} already exists", out.display())); }
    let text = if out.extension().is_some_and(|x| x == "sqc") { f.to_text() } else { serde_json::to_string_pretty(&f.design).unwrap() + "\n" };
    write(out, text.as_bytes())
}
fn load(design: &Path, process: &Option<PathBuf>) -> Res<(Design, Pdk, chip_layout::Layout)> {
    let f = Sqc::from_text(&read(design)?).map_err(|e| e.to_string())?;
    let (d, p) = with_process(f, process)?;
    if d.process.id != p.id || d.process.revision != p.revision {
        return Err(format!("the design is made for process {} revision {}, but {} revision {} was given", d.process.id, d.process.revision, p.id, p.revision));
    }
    let l = chip_layout::elaborate(&d, &p).map_err(|e| e.to_string())?;
    Ok((d, p, l))
}
fn write(p: &Path, data: &[u8]) -> Res<()> {
    std::fs::write(p, data).map_err(|e| format!("{}: {e}", p.display()))
}

fn run() -> Res<bool> {
    match Cli::parse().cmd {
        Cmd::Serve { port, data, ui, open } => {
            if open && server::running(port) {
                println!("Sansqrit Chip already runs at http://127.0.0.1:{port}");
                server::browse(port);
                return Ok(true);
            }
            let s = Store::open(&data).map_err(|e| e.to_string())?;
            server::serve(port, s, ui, open).map_err(|e| e.to_string())?;
            Ok(true)
        }
        Cmd::New { out, shape, qubits, tunable, name } => {
            if out.exists() { return Err(format!("{} already exists", out.display())); }
            let k = match shape { Shape::Chain => templates::Lattice::Chain, Shape::Grid => templates::Lattice::Grid, Shape::HeavySquare => templates::Lattice::HeavySquare, Shape::HeavyHex => templates::Lattice::HeavyHex };
            let d = templates::lattice(&project_id(&out), &name.unwrap_or_else(|| format!("{qubits}-qubit chip")), k, qubits, tunable).map_err(|e| e.to_string())?;
            let text = format!("{}: {} components, {} wires, die {} x {} um", out.display(), d.components.len(), d.wires.len(), d.die.width, d.die.height);
            save_design(&out, Sqc::new(d, Some(Pdk::demo()), None))?;
            println!("{text}");
            Ok(true)
        }
        Cmd::Check { design, process, json } => {
            let (d, p, l) = load(&design, &process)?;
            let r = chip_verify::verify(&d, &p, &l);
            if json { println!("{}", serde_json::to_string_pretty(&r).unwrap()); return Ok(r.errors == 0); }
            for c in &r.checks { println!("{:<4} {:<13} {} {}", if c.count == 0 { "ok" } else { "FAIL" }, c.rule, c.what, c.limit); }
            for i in r.issues.iter().take(50) { println!("{:<8} {:<12} {}{}", i.severity, i.rule, i.message, i.at.map_or(String::new(), |a| format!("  at {:.1}, {:.1} um", a[0], a[1]))); }
            println!("{} errors, {} warnings; {} nets, {} junctions, {} crossovers, {} ground bridges", r.errors, r.warnings, r.nets, r.junctions, r.crossovers, r.ground_bridges);
            Ok(r.errors == 0)
        }
        Cmd::Analyze { design, process, json } => {
            let (d, p, l) = load(&design, &process)?;
            let a = chip_engine::analyze(&d, &p, &l);
            if json { println!("{}", serde_json::to_string_pretty(&a).unwrap()); return Ok(true); }
            println!("{:<8} {:>8} {:>8} {:>6} {:>7} {:>7} {:>8} {:>8} {:>7} {:>9} {:>9}", "qubit", "f01 GHz", "anh MHz", "EJ/EC", "T1 us", "T2 us", "fr GHz", "g MHz", "2chi", "gate err", "read err");
            for q in &a.qubits {
                let r = q.readout.as_ref();
                let o = |v: Option<f64>, k: usize| v.map_or("-".to_string(), |v| format!("{v:.k$}"));
                println!("{:<8} {:>8.4} {:>8.1} {:>6.0} {:>7.1} {:>7.1} {:>8} {:>8} {:>7} {:>9.1e} {:>9}", q.id, q.f01_hz / 1e9, q.alpha_hz / 1e6, q.ej_ec, q.t1_s * 1e6, q.t2_s * 1e6, o(r.map(|r| r.f_hz / 1e9), 4), o(r.map(|r| r.g_hz / 1e6), 1), o(r.map(|r| r.two_chi_hz / 1e6), 2), q.gate_error, r.map_or("-".into(), |r| format!("{:.1e}", r.error)));
            }
            for x in &a.devices {
                if let Some(m) = &x.model { println!("{:<8} {:?}: {} qubits at {:.4} GHz, T1 {:.2e} s, T2* {:.2e} s, T2 {:.2e} s, gate errors {:.1e} and {:.1e}, readout {:.1e}", x.id, x.kind, x.qubits.len(), m.f_hz / 1e9, m.t1_s, m.t2_star_s, m.t2_s, m.gate1_error, m.gate2_error, m.readout_error); }
                if let Some(p) = &x.part { println!("{:<8} {:?}: {}", x.id, x.kind, p.values.iter().map(|v| format!("{} {:.4e} {}", v.label, v.value, v.unit).trim_end().to_string()).collect::<Vec<_>>().join(", ")); }
            }
            for k in &a.couplers { println!("{:<8} {}-{}  off {:.3} MHz at {:.3} flux quanta, on {:.2} MHz at {:.3}", k.id, k.qubits[0], k.qubits[1], k.off_hz / 1e6, k.off_flux, k.on_hz / 1e6, k.on_flux); }
            if let Some(s) = &a.scale { println!("system: {} qubits, {} chips, {} refrigerators, code distance {:?}, {:?} logical qubits", s.physical_qubits, s.chips, s.refrigerators, s.code_distance, s.logical_qubits); }
            println!("cooling at {} K: {}", a.cooling.temperature_k, a.cooling.methods.iter().find(|m| Some(m.id) == a.cooling.choice).map_or("no standard method removes this heat", |m| m.name));
            for c in &a.couplings { println!("{:<8} {}-{}  J {:.2} MHz  ZZ {:.0} kHz  detuning {:.0} MHz", c.wire, c.a, c.b, c.j_hz / 1e6, c.zz_hz / 1e3, c.detuning_hz / 1e6); }
            println!("{} frequency collisions on target; chips without collision: {} as made, {} after laser tuning", a.collisions.len(), pct(&a.yield_as_made), pct(&a.yield_tuned));
            println!("coldest plate under load: {:.1} mK", a.cryostat.mixing_chamber_k * 1e3);
            for v in a.advice.iter().take(30) { println!("{:<5} {} {}: {}", v.level, v.topic, v.object, v.text); }
            Ok(true)
        }
        Cmd::Export { design, out, process, stage, run_id, deck_digest, approval, receipt } => {
            let (d, p, l) = load(&design, &process)?;
            let r = chip_verify::verify(&d, &p, &l);
            let q = Request { stage: match stage { StageArg::Review => Stage::Review, StageArg::SubmissionApproved => Stage::SubmissionApproved, StageArg::FoundryAccepted => Stage::FoundryAccepted }, run_id, deck_digest, approval_reference: approval, foundry_receipt_reference: receipt };
            let k = release::package(&d, &p, &l, &r, &chip_engine::analyze(&d, &p, &l), &q).map_err(|e| e.to_string())?;
            write(&out, &k.zip)?;
            println!("{}: {} files, stage {}, {} rule errors, sha256 {}", out.display(), k.files.len() + 1, k.manifest["stage"].as_str().unwrap(), r.errors, chip_core::sha256(&k.zip));
            Ok(true)
        }
        Cmd::VerifyPackage { package } => {
            let c = release::check_package(&std::fs::read(&package).map_err(|e| format!("{}: {e}", package.display()))?, true)?;
            c.problems.iter().for_each(|p| println!("FAIL {p}"));
            if c.ok { println!("ok: {} files, stage {}, every digest matches and the layout rebuilds byte for byte", c.files, c.stage); }
            Ok(c.ok)
        }
        Cmd::Emulate { design, program, shots, seed, temperature, json } => {
            let f = Sqc::from_text(&read(&design)?).map_err(|e| e.to_string())?;
            let (mut d, p) = with_process(f, &None)?;
            let l = chip_layout::elaborate(&d, &p).map_err(|e| e.to_string())?;
            // the chip is made for one temperature and then used at another
            if let Some(t) = temperature { d.operating.stage_temperature_k = t; d.validate().map_err(|e| e.to_string())?; }
            let text = match emulator::PROGRAMS.iter().find(|x| x.0 == program) { Some(x) => x.3.to_string(), None => read(Path::new(&program))? };
            let r = emulator::run(&emulator::Register::of(&chip_engine::analyze(&d, &p, &l), &l), &emulator::Job { text, shots, seed, on: Default::default(), qubits: vec![], frames: false })?;
            if json { println!("{}", serde_json::to_string_pretty(&r).unwrap()); return Ok(true); }
            println!("qubits {}, {} swaps added, {:.3e} s per run", r.qubits.iter().map(|q| q.name.as_str()).collect::<Vec<_>>().join(" "), r.swaps, r.outcome.seconds);
            for (k, n) in r.outcome.counts.iter().take(16) { println!("{k}  {n:>7}  {:5.1} %", 100.0 * *n as f64 / shots as f64); }
            if let Some(f) = r.outcome.fidelity { println!("fidelity of the result distribution: {f:.4}"); }
            let blind: Vec<_> = r.qubits.iter().filter(|q| q.noise.readout_error > 0.45).map(|q| q.name.as_str()).collect();
            if !blind.is_empty() { println!("note: {} cannot be read (no readout resonator, or too warm), so its result is random", blind.join(" ")); }
            for (n, e) in &r.outcome.budget { println!("expected errors per run, {n}: {e:.4}"); }
            Ok(true)
        }
        Cmd::Arrange { program, out, tunable, name, json } => {
            if out.exists() { return Err(format!("{} already exists", out.display())); }
            let text = match emulator::PROGRAMS.iter().find(|x| x.0 == program.to_string_lossy()) { Some(x) => x.3.to_string(), None => read(&program)? };
            let a = arrange::arrange(&project_id(&out), &name.unwrap_or_else(|| "Chip for a program".into()), &text, tunable)?;
            if json { println!("{}", serde_json::to_string_pretty(&a).unwrap()); } else {
                println!("{}: {} qubits, {} couplings, {} two-qubit gates", out.display(), a.qubits, a.couplings, a.two_qubit_gates);
                println!("swaps needed: {} (on a plain square lattice: {})", a.swaps, a.swaps_plain_grid);
                println!("qubit k of the program sits on Q(k+1); choose Q1, Q2, ... in this order when you run it");
            }
            save_design(&out, Sqc::new(a.design, Some(Pdk::demo()), None))?;
            Ok(true)
        }
        Cmd::Circuit { design, process, json, spice } => {
            let (d, _, l) = load(&design, &process)?;
            let c = circuit::circuit(&l);
            if let Some(f) = &spice { write(f, circuit::spice(&d, &c).as_bytes())?; }
            if json { println!("{}", serde_json::to_string_pretty(&c).unwrap()); return Ok(true); }
            for p in &c.parts {
                println!("{} ({:?}), capacitances in fF, ground on the diagonal", p.id, p.kind);
                println!("  {:<8}{}", "", p.nodes.iter().map(|n| format!("{n:>9}")).collect::<String>());
                for (n, r) in p.nodes.iter().zip(&p.mutual_f) { println!("  {n:<8}{}", r.iter().map(|v| format!("{:>9.3}", v * 1e15)).collect::<String>()); }
                if let Some(j) = &p.junction { println!("  junction {} to {}: Ic {:.2} nA, EJ {:.3} GHz, L {:.3} nH; EC {:.1} MHz", j.from, j.to, j.ic_a * 1e9, j.ej_hz / 1e9, j.lj_h * 1e9, p.ec_hz.unwrap_or(0.0) / 1e6); }
            }
            for r in &c.resonators { println!("{:<8} {:.4} GHz as L {:.4} nH and C {:.2} fF", r.id, r.f_hz / 1e9, r.l_h * 1e9, r.c_f * 1e15); }
            println!("{} lines of {:.2} ohm{}", c.lines.len(), c.z0_ohm, spice.map_or(String::new(), |f| format!("; netlist in {}", f.display())));
            Ok(true)
        }
        Cmd::Palace { design, part, out, process, cell } => {
            let f = Sqc::from_text(&read(&design)?).map_err(|e| e.to_string())?;
            let (d, p) = with_process(f, &process)?;
            let e = palace::export(&d, &p, &part, cell)?;
            write(&out, &palace::archive(&part, &e)?)?;
            println!("{}: {} cells, terminals {}{}", out.display(), e.cells, e.terminals.join(", "), if e.step_um > 0.0 { format!(", curves in steps of {:.1} um", e.step_um) } else { String::new() });
            Ok(true)
        }
        Cmd::Shape { gds, design, out, layer, datatype, cell, metal, id, x, y } => {
            let lib = chip_layout::import::Library::read(&std::fs::read(&gds).map_err(|e| format!("{}: {e}", gds.display()))?)?;
            let Some(layer) = layer else {
                for c in lib.contents() { println!("{}", c.name); for l in &c.layers { println!("  layer {}/{}: {} polygons, {:.1} x {:.1} um", l.layer, l.datatype, l.polygons, l.width_um, l.height_um); } }
                println!("Place one with: sansqrit-chip shape {} DESIGN.sqc OUT.sqc --layer N --datatype N", gds.display());
                return Ok(true);
            };
            let (Some(design), Some(out)) = (design, out) else { return Err("name the design to add the shape to, and the file to write".into()) };
            let (name, layers) = lib.flatten(cell.as_deref())?;
            let polygons = layers.get(&(layer, datatype)).ok_or_else(|| format!("cell '{name}' has nothing on layer {layer}/{datatype}"))?;
            let s = chip_layout::shapes::import(polygons, metal, &format!("{}, cell {name}, layer {layer}/{datatype}", gds.file_name().map_or(String::new(), |f| f.to_string_lossy().into())))?;
            let f = Sqc::from_text(&read(&design)?).map_err(|e| e.to_string())?;
            let about = f.about.clone();
            let (mut d, p) = with_process(f, &None)?;
            if d.component(&id).is_some() { return Err(format!("the design already has a part '{id}'; choose another name with --id")); }
            println!("{id}: pins {}", if s.pins.is_empty() { "none (no line reaches the edge of the drawing)".into() } else { s.pins.iter().map(|p| format!("{} at {:.1}, {:.1} um", p.p, p.x, p.y)).collect::<Vec<_>>().join("; ") });
            let c = chip_core::Component { id: id.clone(), kind: chip_core::Kind::Shape, x: x.unwrap_or(d.die.width / 2.0), y: y.unwrap_or(d.die.height / 2.0), rot: 0, shape: Some(id.clone()), params: Default::default() };
            d.shapes.insert(id, s);
            d.components.push(c);
            chip_layout::elaborate(&d, &p).map_err(|e| e.to_string())?;
            save_design(&out, Sqc::new(d, Some(p), about))?;
            println!("{}", out.display());
            Ok(true)
        }
        Cmd::Examples { id, out } => {
            let Some(id) = id else {
                for c in catalogue::cards() { println!("{:<24} {:<16} {:>7} qubits  {} ({}, {})", c.id, c.about.modality, c.qubits, c.name, c.about.organization, c.about.year); }
                println!("Write one with: sansqrit-chip examples ID --out FOLDER, or all of them with the id 'all'");
                return Ok(true);
            };
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            let mut n = 0;
            for e in catalogue::ENTRIES.iter().filter(|e| id == "all" || e.id == id) { let p = out.join(format!("{}.sqc", e.id)); save_design(&p, e.file().map_err(|e| e.to_string())?)?; println!("{}", p.display()); n += 1; }
            if n == 0 { return Err(format!("no example '{id}'")); }
            Ok(true)
        }
        Cmd::Convert { input, output } => {
            let f = Sqc::from_text(&read(&input)?).map_err(|e| e.to_string())?;
            let about = f.about.clone();
            let (d, p) = with_process(f, &None)?;
            save_design(&output, Sqc::new(d, Some(p), about))?;
            println!("{}", output.display());
            Ok(true)
        }
        Cmd::Library { json, schema } => {
            if schema { println!("{}", serde_json::to_string_pretty(&schema_of_sqc()).unwrap()); return Ok(true); }
            if json { println!("{}", serde_json::to_string_pretty(&server::components()).unwrap()); return Ok(true); }
            println!("# Components\n\nWritten by `sansqrit-chip library`. Every parameter is optional in a file; the default is used when it is missing.\n");
            for e in chip_layout::cells::LIBRARY {
                let v = chip_layout::blocks::environment(e.kind, 13.0);
                println!("## {}\n\n`kind`: `{}`, technology: {}\n\n{}.\n", e.name, serde_json::to_value(e.kind).unwrap().as_str().unwrap(), e.kind.modality(), e.summary);
                println!("Works up to {} K, in fields of {} to {} T{}{}.\n", v.max_temperature_k, v.min_field_t, v.max_field_t, if v.light { ", uses light" } else { "" }, if v.vacuum { ", needs vacuum" } else { "" });
                if !e.pins.is_empty() { println!("Pins: {}\n", e.pins.iter().map(|p| format!("`{}` ({})", p.0, p.1)).collect::<Vec<_>>().join(", ")); }
                if !e.params.is_empty() {
                    println!("| Parameter | Meaning | Unit | Default | Range |\n|---|---|---|---|---|");
                    for p in e.params { println!("| `{}` | {}{} | {} | {} | {} to {} |", p.key, p.label, if p.help.is_empty() { String::new() } else { format!(". {}", p.help) }, p.unit, p.default, p.min, p.max); }
                    println!();
                }
            }
            Ok(true)
        }
        Cmd::Process { file } => {
            let p = Pdk::from_json(&read(&file)?).map_err(|e| e.to_string())?;
            println!("{} revision {} ({:?}), {} layers, {} steps, sha256 {}", p.id, p.revision, p.kind, p.layers.len(), p.steps.len(), p.digest());
            Ok(true)
        }
    }
}
/// JSON Schema of the .sqc format. Kinds and parameter ranges come from the component library, so it cannot fall behind.
fn schema_of_sqc() -> serde_json::Value {
    use serde_json::json;
    let obj = |need: &[&str], props: serde_json::Value| json!({ "type": "object", "additionalProperties": false, "required": need, "properties": props });
    let text = json!({ "type": "string" });
    let id = json!({ "type": "string", "pattern": "^[A-Za-z0-9_-]{1,64}$" });
    let range = |lo: f64, hi: f64, what: &str| json!({ "type": "number", "minimum": lo, "maximum": hi, "description": what });
    let kinds: Vec<_> = chip_layout::cells::LIBRARY.iter().map(|e| serde_json::to_value(e.kind).unwrap()).collect();
    let per_kind: Vec<_> = chip_layout::cells::LIBRARY.iter().zip(&kinds).map(|(e, k)| {
        let ps: serde_json::Map<_, _> = e.params.iter().map(|p| (p.key.to_string(), json!({ "type": "number", "minimum": p.min, "maximum": p.max, "default": p.default, "description": format!("{}{}", p.label, if p.unit.is_empty() { String::new() } else { format!(" ({})", p.unit) }) }))).collect();
        json!({ "if": { "properties": { "kind": { "const": k } } }, "then": { "properties": { "params": { "type": "object", "additionalProperties": false, "properties": ps } } } })
    }).collect();
    let mut component = obj(&["id", "kind", "x", "y"], json!({
        "id": id, "kind": { "enum": kinds }, "x": range(-1e6, 1e6, "um, origin at the lower left corner of the die"), "y": range(-1e6, 1e6, "um, upwards"),
        "rot": { "enum": [0, 90, 180, 270], "description": "degrees counterclockwise" }, "params": { "type": "object" },
        "shape": { "type": "string", "description": "only for kind shape: name of a drawing in shapes" }
    }));
    component["allOf"] = json!(per_kind);
    let pin = obj(&["c", "p"], json!({ "c": { "type": "string", "description": "component id" }, "p": { "type": "string", "description": "pin name, see COMPONENTS.md" } }));
    let named = obj(&["id", "revision"], json!({ "id": text, "revision": text }));
    let design = obj(&["schema_version", "project_id", "name", "technology", "process", "operating", "die"], json!({
        "schema_version": { "type": "string", "pattern": "^1\\." }, "project_id": id, "name": text,
        "technology": { "enum": [chip_core::TRANSMON, chip_core::HYBRID], "description": "hybrid allows every component" },
        "process": named,
        "operating": obj(&["stage_temperature_k"], json!({ "stage_temperature_k": range(0.001, 400.0, "kelvin; at most 1 for superconducting_transmon"), "magnetic_field_t": range(0.0, 15.0, "tesla") })),
        "die": obj(&["width", "height"], json!({ "width": range(1000.0, 300_000.0, "um"), "height": range(1000.0, 300_000.0, "um") })),
        "options": obj(&[], json!({ "ground_bridges": { "type": "boolean" }, "flux_holes": { "type": "boolean" }, "corner_marks": { "type": "boolean" }, "cpw_width": range(1.0, 100.0, "um"), "cpw_gap": range(1.0, 100.0, "um"), "bend_radius": range(5.0, 1000.0, "um"),
            "flip_chip": obj(&[], json!({ "gap_um": range(1.0, 100.0, "vacuum between the two chips"), "margin_um": range(200.0, 20_000.0, "rim of the die that stays uncovered"), "bump_pitch_um": range(60.0, 5000.0, "distance between ground bumps") })) })),
        "components": { "type": "array", "items": component },
        "shapes": { "type": "object", "description": "drawings for parts of kind shape, um around their centre", "additionalProperties": obj(&["etch"], json!({
            "source": text, "etch": { "type": "array", "description": "polygons where the metal is removed", "minItems": 1, "items": { "type": "array", "minItems": 3, "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } } },
            "pins": { "type": "array", "maxItems": 8, "items": obj(&["p", "x", "y", "dir"], json!({ "p": { "enum": ["p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8"] }, "x": { "type": "number" }, "y": { "type": "number" }, "dir": { "enum": [0, 90, 180, 270] } })) } })) },
        "wires": { "type": "array", "items": obj(&["id", "a", "b"], json!({ "id": id, "a": pin, "b": pin, "path": { "type": "array", "description": "waypoints in um; leave out for automatic routing", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } } })) },
        "system": obj(&["physical_qubits", "wiring", "gate_error", "logical_error"], json!({ "physical_qubits": { "type": "integer", "minimum": 1, "maximum": 100_000_000 }, "wiring": { "enum": ["direct", "multiplexed", "cryo_cmos"] }, "gate_error": range(1e-7, 0.5, "of a two-qubit gate"), "logical_error": range(1e-30, 0.5, "per logical qubit and round") }))
    }));
    let about = obj(&[], json!({
        "summary": text, "organization": text, "year": { "type": "integer", "minimum": 0 }, "modality": text, "origin": { "enum": ["", "reconstruction", "concept"] },
        "published": { "type": "array", "items": obj(&["what", "value", "source"], json!({ "what": text, "value": text, "source": text })) },
        "differences": { "type": "array", "items": text }
    }));
    let mut s = obj(&["format", "sqc_version", "design"], json!({
        "format": { "const": chip_core::sqc::FORMAT }, "sqc_version": { "type": "string", "pattern": "^1\\." }, "created_with": text, "about": about, "design": design,
        "process": { "type": "object", "description": "complete process file; leave it out to use a bundled one" },
        "design_sha256": { "type": "string", "description": "leave it out when you write or edit a file by hand" }
    }));
    s["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    s["title"] = json!("Sansqrit chip file (.sqc)");
    s
}
fn pct(y: &Option<chip_physics::system::Yield>) -> String {
    y.as_ref().map_or("n/a".into(), |y| format!("{:.1} %", y.fraction * 100.0))
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => { eprintln!("error: {e}"); ExitCode::from(2) }
    }
}
