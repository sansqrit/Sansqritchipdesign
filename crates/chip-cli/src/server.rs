//! Local HTTP server. It listens on 127.0.0.1 only, and refuses requests that another web site could have caused.
use chip_core::sqc::Sqc;
use chip_core::{sha256, Design, Pdk};
use chip_engine::release::{self, Request as Release};
use chip_engine::store::{Store, StoreError};
use chip_engine::{analysis, arrange, catalogue, circuit, emulator, palace, templates, Analysis};
use chip_layout::{geom, import::Library, Layout};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_http::{Header, Method, Request, Response, Server};

const LIMIT: usize = 64 << 20;
macro_rules! ui { ($($p:literal => $t:literal),* $(,)?) => { &[$((concat!("/", $p), $t, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/", $p)) as &[u8])),*] }; }
static FILES: &[(&str, &str, &[u8])] = ui! {
    "index.html" => "text/html; charset=utf-8", "vendor/app.css" => "text/css", "vendor/ui.js" => "text/javascript", "vendor/charts.js" => "text/javascript",
    "chip.css" => "text/css", "main.js" => "text/javascript", "state.js" => "text/javascript", "canvas.js" => "text/javascript", "designer.js" => "text/javascript", "pages.js" => "text/javascript",
    "emulator.js" => "text/javascript", "library.js" => "text/javascript", "learn.js" => "text/javascript",
};

struct Fail(u16, String);
impl From<chip_core::ChipError> for Fail { fn from(e: chip_core::ChipError) -> Self { Fail(422, e.to_string()) } }
impl From<serde_json::Error> for Fail { fn from(e: serde_json::Error) -> Self { Fail(400, format!("request: {e}")) } }
impl From<StoreError> for Fail {
    fn from(e: StoreError) -> Self {
        Fail(match e { StoreError::NotFound(_) => 404, StoreError::Conflict(_) => 409, StoreError::Bad(_) => 422, StoreError::Io(_) => 500 }, e.to_string())
    }
}
enum Out { Json(Value), Bytes(Vec<u8>, &'static str) }
type Res = Result<Out, Fail>;

/// Geometry of a recent design, and its analysis once somebody asked for it.
struct Built { l: Arc<Layout>, a: OnceLock<Analysis> }
struct App {
    store: Store,
    recent: Mutex<Vec<(String, Arc<Built>)>>,
    ui: Option<std::path::PathBuf>,
}

#[derive(Deserialize)]
struct WithDesign {
    design: Value,
    #[serde(default)]
    release: Option<Release>,
    #[serde(default)]
    qubit: String,
    #[serde(default)]
    pulse: Option<chip_physics::pulse::Pulse>,
    #[serde(default)]
    centre_ghz: Option<f64>,
    #[serde(default)]
    job: Option<emulator::Job>,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    shots: Option<usize>,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    clock_hz: Option<f64>,
    /// Emulate the finished chip at this temperature instead of the one it was designed for.
    #[serde(default)]
    temperature_k: Option<f64>,
    /// Smallest mesh cell for Palace.
    #[serde(default)]
    cell_um: Option<f64>,
}
#[derive(Deserialize)]
struct Cooling { target_k: f64, mass_kg: f64, heat_w: f64 }
#[derive(Deserialize)]
struct Film { tc_k: f64, lambda_nm: f64, thickness_nm: f64, field_t: f64, er: f64, f_hz: f64 }
#[derive(Deserialize)]
struct NewChip { id: String, name: String, shape: Option<templates::Lattice>, /// Arrange the qubits for this program.
    #[serde(default)] program: Option<String>, #[serde(default)] qubits: usize, #[serde(default)] tunable: bool, #[serde(default)] hybrid: bool }
#[derive(Deserialize)]
struct Save { design: Value, base: Option<String> }

fn at(d: &Design, p: &Pdk, b: &Built, t: Option<f64>) -> Result<emulator::Register, Fail> {
    match t {
        Some(t) if t != d.operating.stage_temperature_k => {
            if !(0.001..=400.0).contains(&t) { return Err(Fail(422, "the temperature must be 0.001 to 400 K".into())); }
            Ok(emulator::at(d, p, &b.l, b.a.get_or_init(|| chip_engine::analyze(d, p, &b.l)), t))
        }
        _ => Ok(reg(d, p, b)),
    }
}
fn reg(d: &Design, p: &Pdk, b: &Built) -> emulator::Register { emulator::Register::of(b.a.get_or_init(|| chip_engine::analyze(d, p, &b.l)), &b.l) }
fn sample(l: &[(&str, &str, &str, &str)]) -> Value { l.iter().map(|x| json!({ "id": x.0, "name": x.1, "about": x.2, "text": x.3 })).collect() }
/// The component library with technology, operating limits and what each pin carries.
pub fn components() -> Value {
    use chip_layout::blocks;
    chip_layout::cells::LIBRARY.iter().map(|e| {
        let mut v = json!(e);
        v["modality"] = json!(e.kind.modality());
        v["holds_qubits"] = json!(e.kind.holds_qubits());
        v["environment"] = json!(blocks::environment(e.kind, 13.0));
        v["carries"] = e.pins.iter().map(|p| json!(match blocks::medium(e.kind, p.0) { blocks::Medium::Electrical => "metal", blocks::Medium::Optical => "light", blocks::Medium::Transport => "ions" })).collect();
        v
    }).collect()
}
fn flat(c: &[geom::P]) -> Vec<i32> { c.iter().flat_map(|p| [p.x, p.y]).collect() }

impl App {
    fn open(&self, v: &Value) -> Result<(Design, Pdk, Arc<Layout>), Fail> { let (d, p, b) = self.built(v)?; Ok((d, p, b.l.clone())) }
    fn built(&self, v: &Value) -> Result<(Design, Pdk, Arc<Built>), Fail> {
        let d = Design::from_json(&v.to_string())?;
        let p = self.store.process(&d.process.id, &d.process.revision)?;
        let key = d.digest() + &p.digest();
        if let Some(x) = self.recent.lock().unwrap().iter().find(|x| x.0 == key) { return Ok((d, p, x.1.clone())); }
        let l = Arc::new(Built { l: Arc::new(chip_layout::elaborate(&d, &p)?), a: OnceLock::new() });
        let mut r = self.recent.lock().unwrap();
        r.retain(|x| x.0 != key);
        r.push((key, l.clone()));
        if r.len() > 6 { r.remove(0); }
        Ok((d, p, l))
    }
    fn api(&self, m: &Method, path: &str, body: &[u8]) -> Res {
        let parts: Vec<&str> = path.trim_matches('/').split('/').skip(1).collect();
        let post = *m == Method::Post;
        let with = || -> Result<WithDesign, Fail> { Ok(serde_json::from_slice(body)?) };
        Ok(Out::Json(match (m, parts.as_slice()) {
            (Method::Get, ["library"]) => json!({ "version": env!("CARGO_PKG_VERSION"), "components": components(), "programs": sample(emulator::PROGRAMS), "controller": sample(emulator::CONTROLLER), "materials": emulator::MATERIALS, "processes": self.store.processes()?,
                "assumptions": { "gate_time_s": analysis::GATE_TIME, "readout_time_s": analysis::READOUT_TIME, "readout_efficiency": analysis::READOUT_EFFICIENCY } }),
            (_, ["build"]) if post => {
                let (d, _, l) = self.open(&with()?.design)?;
                let mut extra: std::collections::BTreeMap<String, Vec<Vec<i32>>> = Default::default();
                for (p, c) in &l.extra { extra.entry(json!(p).as_str().unwrap().into()).or_default().push(flat(c)); }
                extra.insert("bridge_pad".into(), l.bridges.iter().filter(|b| !b.flip).flat_map(|b| &b.pads).map(|c| flat(c)).collect());
                extra.insert("bridge_span".into(), l.bridges.iter().filter(|b| !b.flip).map(|b| flat(&b.span)).collect());
                extra.remove("lvs_cut");
                json!({ "digest": d.digest(), "etch": l.etch.iter().map(|s| s.iter().map(|c| flat(c)).collect::<Vec<_>>()).collect::<Vec<_>>(), "extra": extra,
                    "cap": l.cap, "wires": l.wires, "boxes": l.boxes, "qubits": l.qubits, "resonators": l.resonators, "issues": l.issues,
                    "pins": l.pins.iter().filter(|p| p.p == "q").cloned().chain(d.components.iter().flat_map(|c| chip_layout::pins_of(&d, c))).collect::<Vec<_>>() })
            }
            (_, ["check"]) if post => { let (d, p, l) = self.open(&with()?.design)?; json!(chip_verify::verify(&d, &p, &l)) }
            (_, ["analyze"]) if post => { let (d, p, b) = self.built(&with()?.design)?; json!(b.a.get_or_init(|| chip_engine::analyze(&d, &p, &b.l))) }
            (_, ["tuning"]) if post => {
                let w = with()?;
                let (_, p, l) = self.open(&w.design)?;
                json!(analysis::tuning(l.qubits.iter().find(|q| q.id == w.qubit).ok_or(Fail(404, "no such qubit".into()))?, &p))
            }
            (_, ["pulse"]) if post => {
                let w = with()?;
                let (d, p, l) = self.open(&w.design)?;
                let a = chip_engine::analyze(&d, &p, &l);
                let q = a.qubits.iter().find(|q| q.id == w.qubit).ok_or(Fail(404, "no such qubit".into()))?;
                let u = w.pulse.ok_or(Fail(400, "no pulse given".into()))?;
                if !(1e-9..=2e-6).contains(&u.duration) || u.angle.abs() > 200.0 || u.detuning.abs() > 1e9 || u.drag.abs() > 10.0 { return Err(Fail(422, "pulse is outside the supported range (1 ns to 2 us)".into())); }
                let nth = q.excited_population / (1.0 - 2.0 * q.excited_population).max(1e-9);
                json!(chip_physics::pulse::evolve(q.alpha_hz, q.t1_s, q.t2_s, q.excited_population, nth, u, 160))
            }
            (_, ["assign"]) if post => {
                let w = with()?;
                let (mut d, _, l) = self.open(&w.design)?;
                let c = w.centre_ghz.unwrap_or(5.0);
                if !(3.0..=8.0).contains(&c) { return Err(Fail(422, "the centre frequency must be 3 to 8 GHz".into())); }
                let m = templates::assign(&mut d, c * 1e9, &l);
                json!({ "design": d, "margin_hz": m })
            }
            (_, ["template"]) if post => {
                let n: NewChip = serde_json::from_slice(body)?;
                if let Some(text) = &n.program { return Ok(Out::Json(json!(arrange::arrange(&n.id, &n.name, text, n.tunable).map_err(|e| Fail(422, e))?))); }
                let d = match n.shape { Some(s) => templates::lattice(&n.id, &n.name, s, n.qubits, n.tunable)?, None if n.hybrid => Design::blank_hybrid(&n.id, &n.name, 5000.0, 5000.0), None => Design::blank(&n.id, &n.name, 5000.0, 5000.0) };
                d.validate()?;
                json!(d)
            }
            (_, ["gates"]) if post => {
                let w = with()?;
                let (d, p, l) = self.open(&w.design)?;
                let g = release::write_gds(&d, &p, &l);
                let back = release::readback(&d, &p, &l, &g).unwrap_or_else(|e| vec![e]);
                let r = chip_verify::verify(&d, &p, &l);
                json!({ "gates": release::gates(&d, &p, &r, &back, &w.release.unwrap_or_else(Release::review)), "gds_bytes": g.len(), "gds_sha256": sha256(&g), "wafer": release::wafer_map(&d, &p) })
            }
            (_, ["export"]) if post => {
                let w = with()?;
                let (d, p, l) = self.open(&w.design)?;
                let r = chip_verify::verify(&d, &p, &l);
                return Ok(Out::Bytes(release::package(&d, &p, &l, &r, &chip_engine::analyze(&d, &p, &l), &w.release.unwrap_or_else(Release::review))?.zip, "application/zip"));
            }
            (_, ["gds"]) if post => { let (d, p, l) = self.open(&with()?.design)?; return Ok(Out::Bytes(release::write_gds(&d, &p, &l), "application/octet-stream")); }
            (_, ["circuit"]) if post => { let (_, _, l) = self.open(&with()?.design)?; json!(circuit::circuit(&l)) }
            (_, ["netlist"]) if post => { let (d, _, l) = self.open(&with()?.design)?; return Ok(Out::Bytes(circuit::spice(&d, &circuit::circuit(&l)).into_bytes(), "text/plain; charset=utf-8")); }
            (_, ["palace"]) if post => {
                let w = with()?;
                let d = Design::from_json(&w.design.to_string())?;
                let p = self.store.process(&d.process.id, &d.process.revision)?;
                let e = palace::export(&d, &p, &w.qubit, w.cell_um.unwrap_or(3.0)).map_err(|e| Fail(422, e))?;
                return Ok(Out::Bytes(palace::archive(&w.qubit, &e).map_err(|e| Fail(422, e))?, "application/zip"));
            }
            // a mask file from another program: first its contents, then one layer of one cell as a drawing
            (_, ["mask"]) if post => json!(Library::read(body).map_err(|e| Fail(422, e))?.contents()),
            (_, ["mask", cell, layer, datatype, what]) if post => {
                let l = Library::read(body).map_err(|e| Fail(422, e))?;
                let bad = || Fail(400, "unknown cell or layer".into());
                let name = l.contents().get(cell.parse::<usize>().map_err(|_| bad())?).ok_or_else(bad)?.name.clone();
                let key = (layer.parse().map_err(|_| bad())?, datatype.parse().map_err(|_| bad())?);
                let (_, layers) = l.flatten(Some(&name)).map_err(|e| Fail(422, e))?;
                json!(chip_layout::shapes::import(layers.get(&key).ok_or_else(bad)?, *what == "metal", &format!("cell {name}, layer {}/{}", key.0, key.1)).map_err(|e| Fail(422, e))?)
            }
            (_, ["check-package"]) if post => json!(release::check_package(body, true).map_err(|e| Fail(422, e))?),
            (_, ["process"]) if post => {
                let p = Pdk::from_json(std::str::from_utf8(body).map_err(|_| Fail(400, "not a text file".into()))?)?;
                self.store.add_process(&p)?;
                json!({ "id": p.id, "revision": p.revision })
            }
            (Method::Get, ["catalogue"]) => json!(catalogue::cards()),
            (Method::Get, ["catalogue", id]) => { let e = catalogue::find(id).ok_or(Fail(404, "no such example".into()))?; return Ok(Out::Bytes(e.file()?.to_text().into_bytes(), "application/json")); }
            // opening an example makes a project of its own, so that it can be changed freely
            (_, ["catalogue", id]) if post => { let e = catalogue::find(id).ok_or(Fail(404, "no such example".into()))?; json!({ "id": self.store.import(e.file()?)? }) }
            (_, ["import"]) if post => {
                let f = Sqc::from_text(std::str::from_utf8(body).map_err(|_| Fail(400, "not a text file".into()))?)?;
                // refuse a file that cannot be built before it becomes a project
                for c in &f.design.components { chip_layout::cells::check_params(c)?; }
                json!({ "id": self.store.import(f)? })
            }
            (Method::Get, ["projects", id, "sqc"]) => return Ok(Out::Bytes(self.store.file(id)?.to_text().into_bytes(), "application/json")),
            (_, ["emulate"]) if post => {
                let w = with()?;
                let (d, p, b) = self.built(&w.design)?;
                let job = w.job.ok_or(Fail(400, "no program given".into()))?;
                json!(emulator::run(&at(&d, &p, &b, w.temperature_k)?, &job).map_err(|e| Fail(422, e))?)
            }
            (_, ["qubits"]) if post => { let (d, p, b) = self.built(&with()?.design)?; json!(reg(&d, &p, &b).sites) }
            (_, ["experiment"]) if post => {
                let w = with()?;
                let (d, p, b) = self.built(&w.design)?;
                json!(emulator::experiment(&at(&d, &p, &b, w.temperature_k)?, &w.kind, &w.qubit, w.shots.unwrap_or(500), w.seed).map_err(|e| Fail(422, e))?)
            }
            (_, ["warm"]) if post => {
                let (d, p, b) = self.built(&with()?.design)?;
                json!(emulator::temperature_sweep(&d, &p, &b.l, b.a.get_or_init(|| chip_engine::analyze(&d, &p, &b.l)), 800).map_err(|e| Fail(422, e))?)
            }
            (_, ["control"]) if post => {
                let w = with()?;
                let (d, p, b) = self.built(&w.design)?;
                json!(emulator::control(&at(&d, &p, &b, w.temperature_k)?, &d, &w.text, w.shots.unwrap_or(200), w.seed, w.clock_hz).map_err(|e| Fail(422, e))?)
            }
            (_, ["optics"]) if post => { let (d, p, b) = self.built(&with()?.design)?; let a = b.a.get_or_init(|| chip_engine::analyze(&d, &p, &b.l)); json!(emulator::optics(&d, &b.l, &a.devices)) }
            (_, ["cooldown"]) if post => {
                let c: Cooling = serde_json::from_slice(body)?;
                if !(0.007..=300.0).contains(&c.target_k) || !(0.01..=10_000.0).contains(&c.mass_kg) || !(0.0..=1000.0).contains(&c.heat_w) { return Err(Fail(422, "target 0.007 to 300 K, mass 0.01 to 10000 kg, heat 0 to 1000 W".into())); }
                json!({ "curve": chip_physics::cryo::cooldown(c.target_k, c.mass_kg, c.heat_w), "methods": chip_physics::cryo::options(c.target_k, c.heat_w) })
            }
            (_, ["superconductor"]) if post => {
                let c: Film = serde_json::from_slice(body)?;
                if !(0.1..=150.0).contains(&c.tc_k) || !(5.0..=5000.0).contains(&c.lambda_nm) || !(5.0..=5000.0).contains(&c.thickness_nm) || !(0.0..=100.0).contains(&c.field_t) || !(1.0..=30.0).contains(&c.er) || !(1e8..=1e11).contains(&c.f_hz) { return Err(Fail(422, "a film value is outside the supported range".into())); }
                json!(emulator::superconductor(c.tc_k, c.lambda_nm, c.thickness_nm, c.field_t, c.er, c.f_hz))
            }
            (Method::Get, ["projects"]) => json!(self.store.list()?),
            (Method::Get, ["projects", id]) => { let d = self.store.load(id)?; json!({ "digest": d.digest(), "design": d, "about": self.store.about(id)? }) }
            (Method::Put, ["projects", id]) => {
                let s: Save = serde_json::from_slice(body)?;
                let d = Design::from_json(&s.design.to_string())?;
                if d.project_id != *id { return Err(Fail(400, "project id does not match the address".into())); }
                json!({ "digest": self.store.save(&d, s.base.as_deref())? })
            }
            (Method::Delete, ["projects", id]) => { self.store.remove(id)?; json!({}) }
            (Method::Get, ["projects", id, "revisions"]) => json!(self.store.revisions(id)?),
            (_, ["projects", id, "revisions"]) if post => { let v: Value = serde_json::from_slice(body)?; json!(self.store.commit(id, v["note"].as_str().unwrap_or(""))?) }
            _ => return Err(Fail(404, "unknown address".into())),
        }))
    }
    fn handle(&self, r: &mut Request, port: u16) -> Res {
        let head = |n: &str| r.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(n)).map(|h| h.value.as_str().to_string());
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        if !head("Host").is_some_and(|h| hosts.contains(&h)) { return Err(Fail(403, "unexpected host name".into())); }
        if head("Origin").is_some_and(|o| !hosts.iter().any(|h| o == format!("http://{h}"))) { return Err(Fail(403, "requests from other sites are refused".into())); }
        let (m, path) = (r.method().clone(), r.url().split('?').next().unwrap_or("/").to_string());
        if path.starts_with("/api/") {
            // a custom header cannot be sent across sites without permission, which this server never gives
            if m != Method::Get && head("X-Sansqrit").as_deref() != Some("1") { return Err(Fail(403, "missing X-Sansqrit header".into())); }
            if r.body_length().unwrap_or(0) > LIMIT { return Err(Fail(413, "request is too large".into())); }
            let mut body = vec![];
            r.as_reader().take(LIMIT as u64 + 1).read_to_end(&mut body).map_err(|e| Fail(400, e.to_string()))?;
            if body.len() > LIMIT { return Err(Fail(413, "request is too large".into())); }
            return self.api(&m, &path, &body);
        }
        if m != Method::Get { return Err(Fail(405, "not allowed".into())); }
        let p = if path == "/" { "/index.html" } else { &path };
        let f = FILES.iter().find(|f| f.0 == p).ok_or(Fail(404, "not found".into()))?;
        let data = match &self.ui { Some(d) => std::fs::read(d.join(&p[1..])).map_err(|e| Fail(500, e.to_string()))?, None => f.2.to_vec() };
        Ok(Out::Bytes(data, f.1))
    }
}

/// Whether this program, and not another one, answers on the port.
pub fn running(port: u16) -> bool {
    use std::io::Write;
    use std::time::Duration;
    let ask = || -> std::io::Result<String> {
        let mut s = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s, "GET / HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n")?;
        let mut page = vec![];
        s.take(1 << 16).read_to_end(&mut page)?;
        Ok(String::from_utf8_lossy(&page).into())
    };
    port != 0 && ask().is_ok_and(|p| p.contains("<title>Sansqrit Chip</title>"))
}
pub fn browse(port: u16) {
    let url = format!("http://127.0.0.1:{port}");
    let (program, args): (&str, &[&str]) = if cfg!(windows) { ("rundll32", &["url.dll,FileProtocolHandler"]) } else if cfg!(target_os = "macos") { ("open", &[]) } else { ("xdg-open", &[]) };
    let quiet = std::process::Stdio::null;
    if std::process::Command::new(program).args(args).arg(&url).stdout(quiet()).stderr(quiet()).spawn().is_err() { println!("Open {url} in your browser."); }
}

pub fn serve(port: u16, store: Store, ui: Option<std::path::PathBuf>, open: bool) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = Arc::new(Server::http(("127.0.0.1", port)).map_err(|e| format!("port {port} cannot be used ({e}); choose another one with --port"))?);
    let port = server.server_addr().to_ip().map_or(port, |a| a.port());
    println!("Sansqrit Chip is running at http://127.0.0.1:{port}  (Ctrl+C to stop)");
    if open { browse(port); }
    let app = Arc::new(App { store, recent: Mutex::new(vec![]), ui });
    let hs: Vec<_> = (0..4).map(|_| {
        let (s, app) = (server.clone(), app.clone());
        std::thread::spawn(move || while let Ok(mut r) = s.recv() {
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.handle(&mut r, port))).unwrap_or_else(|_| Err(Fail(500, "internal error; the design was not changed".into())));
            let (code, data, kind) = match out {
                Ok(Out::Json(v)) => (200, serde_json::to_vec(&v).unwrap(), "application/json"),
                Ok(Out::Bytes(b, k)) => (200, b, k),
                Err(Fail(c, m)) => (c, serde_json::to_vec(&json!({ "error": m })).unwrap(), "application/json"),
            };
            let mut resp = Response::from_data(data).with_status_code(code);
            for (k, v) in [("Content-Type", kind), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"),
                ("Content-Security-Policy", "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")] {
                resp.add_header(Header::from_bytes(k, v).unwrap());
            }
            let _ = r.respond(resp);
        })
    }).collect();
    hs.into_iter().for_each(|h| { let _ = h.join(); });
    Ok(())
}
