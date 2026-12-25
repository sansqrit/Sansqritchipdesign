//! Runs the real program: the server over HTTP and the command line on files.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const EXE: &str = env!("CARGO_BIN_EXE_sansqrit-chip");

struct Running { child: Child, port: u16, dir: PathBuf }
impl Drop for Running { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); let _ = std::fs::remove_dir_all(&self.dir); } }

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sansqrit-chip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn start(name: &str) -> Running {
    let dir = folder(name);
    let mut child = Command::new(EXE).args(["serve", "--port", "0", "--data"]).arg(&dir).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port = line.split("127.0.0.1:").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    Running { child, port, dir }
}
impl Running {
    /// Sends one request with exactly the given extra headers. HTTP/1.0 keeps the reply in one piece.
    fn raw(&self, method: &str, path: &str, host: &str, extra: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(s, "{method} {path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n", body.len()).unwrap();
        s.write_all(body).unwrap();
        let mut all = vec![];
        s.read_to_end(&mut all).unwrap();
        let cut = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&all[..cut]).to_string();
        (head.split(' ').nth(1).unwrap().parse().unwrap(), head, all[cut + 4..].to_vec())
    }
    fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let b = if body.is_null() { vec![] } else { body.to_string().into_bytes() };
        let (c, _, data) = self.raw(method, path, &format!("127.0.0.1:{}", self.port), "X-Sansqrit: 1\r\n", &b);
        (c, serde_json::from_slice(&data).unwrap_or(Value::Null))
    }
}

#[test]
fn other_sites_cannot_reach_the_server() {
    let s = start("guard");
    let host = format!("localhost:{}", s.port);
    let (c, head, page) = s.raw("GET", "/", &host, "", b"");
    assert_eq!(c, 200);
    assert!(head.contains("Content-Security-Policy") && String::from_utf8_lossy(&page).contains("Sansqrit Chip"));
    for f in ["main.js", "state.js", "canvas.js", "designer.js", "pages.js", "emulator.js", "library.js", "learn.js", "chip.css", "vendor/app.css", "vendor/ui.js", "vendor/charts.js"] {
        assert_eq!(s.raw("GET", &format!("/{f}"), &host, "", b"").0, 200, "{f}");
    }
    assert_eq!(s.raw("GET", "/api/library", "evil.example", "", b"").0, 403, "DNS rebinding");
    assert_eq!(s.raw("POST", "/api/template", &host, "Origin: https://evil.example\r\nX-Sansqrit: 1\r\n", b"{}").0, 403, "foreign origin");
    assert_eq!(s.raw("POST", "/api/template", &host, "", b"{}").0, 403, "no header");
    assert_eq!(s.raw("GET", "/..%2f..%2fCargo.toml", &host, "", b"").0, 404);
    assert_eq!(s.raw("GET", "/../Cargo.toml", &host, "", b"").0, 404);
    assert_eq!(s.raw("POST", "/", &host, "", b"").0, 405);
}

#[test]
fn a_design_goes_from_template_to_package() {
    let s = start("flow");
    let (c, d) = s.call("POST", "/api/template", json!({ "id": "one", "name": "One", "shape": "chain", "qubits": 2, "tunable": true }));
    assert_eq!(c, 200, "{d}");
    let with = |extra: Value| { let mut v = json!({ "design": d }); v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); v };
    let (c, first) = s.call("PUT", "/api/projects/one", json!({ "design": d, "base": null }));
    assert_eq!(c, 200, "{first}");
    // a second window that still has the old state must not overwrite newer work
    let mut newer = d.clone();
    newer["name"] = json!("Newer");
    assert_eq!(s.call("PUT", "/api/projects/one", json!({ "design": newer, "base": first["digest"] })).0, 200);
    assert_eq!(s.call("PUT", "/api/projects/one", json!({ "design": d, "base": first["digest"] })).0, 409);
    assert_eq!(s.call("PUT", "/api/projects/two", json!({ "design": d, "base": null })).0, 400);
    assert_eq!(s.call("GET", "/api/projects/one", Value::Null).1["design"]["name"], "Newer");
    assert_eq!(s.call("GET", "/api/projects/missing", Value::Null).0, 404);
    assert!(s.call("GET", "/api/projects/..%5c..", Value::Null).0 >= 400);
    assert_eq!(s.call("POST", "/api/projects/one/revisions", json!({ "note": "first" })).0, 200);
    assert_eq!(s.call("GET", "/api/projects/one/revisions", Value::Null).1.as_array().unwrap().len(), 1);

    let (c, b) = s.call("POST", "/api/build", with(json!({})));
    assert!(c == 200 && !b["etch"].as_array().unwrap().is_empty() && b["qubits"].as_array().unwrap().len() == 2);
    assert_eq!(s.call("POST", "/api/check", with(json!({}))).1["errors"], 0);
    assert!(s.call("POST", "/api/analyze", with(json!({}))).1["qubits"][0]["t1_s"].as_f64().unwrap() > 1e-6);
    let pulse = |ns: f64| with(json!({ "qubit": "Q1", "pulse": { "duration": ns * 1e-9, "angle": std::f64::consts::PI, "drag": 1.0, "detuning": 0.0, "square": false } }));
    assert_eq!(s.call("POST", "/api/pulse", pulse(30.0)).0, 200);
    assert_eq!(s.call("POST", "/api/pulse", pulse(1e9)).0, 422);
    assert_eq!(s.call("POST", "/api/tuning", with(json!({ "qubit": "Q1" }))).0, 200);
    assert_eq!(s.call("POST", "/api/tuning", with(json!({ "qubit": "nobody" }))).0, 404);
    assert_eq!(s.call("POST", "/api/assign", with(json!({ "centre_ghz": 99.0 }))).0, 422);
    assert_eq!(s.call("POST", "/api/assign", with(json!({ "centre_ghz": 5.0 }))).0, 200);

    // review works; a submission with the demonstration process does not, whatever is filled in
    let submit = json!({ "release": { "stage": "submission_approved", "run_id": "R1", "deck_digest": "a".repeat(64), "approval_reference": "T-1", "foundry_receipt_reference": "" } });
    let (c, e) = s.call("POST", "/api/export", with(submit));
    assert!(c == 422 && e["error"].is_string(), "{e}");
    let host = format!("127.0.0.1:{}", s.port);
    let (c, _, zip) = s.raw("POST", "/api/export", &host, "X-Sansqrit: 1\r\n", with(json!({})).to_string().as_bytes());
    assert!(c == 200 && zip.starts_with(b"PK"));
    let (_, _, r) = s.raw("POST", "/api/check-package", &host, "X-Sansqrit: 1\r\n", &zip);
    assert_eq!(serde_json::from_slice::<Value>(&r).unwrap()["ok"], true);
    assert_eq!(s.raw("POST", "/api/check-package", &host, "X-Sansqrit: 1\r\n", b"not a zip").0, 422);

    for bad in ["", "{", "[]", "{\"design\":{}}", "{\"design\":null}"] {
        assert!((400..500).contains(&s.raw("POST", "/api/build", &host, "X-Sansqrit: 1\r\n", bad.as_bytes()).0), "{bad}");
    }
    assert_eq!(s.call("DELETE", "/api/projects/one", Value::Null).0, 200);
    assert_eq!(s.call("GET", "/api/projects", Value::Null).1, json!([]));
    assert!(s.dir.join("_trash").read_dir().unwrap().next().is_some(), "deleted work can be recovered");
}

#[test]
fn examples_files_and_emulator() {
    let s = start("sqc");
    let host = format!("127.0.0.1:{}", s.port);
    let post = |path: &str, body: &[u8]| { let (c, _, d) = s.raw("POST", path, &host, "X-Sansqrit: 1\r\n", body); (c, serde_json::from_slice::<Value>(&d).unwrap_or(Value::Null)) };
    assert!(s.call("GET", "/api/catalogue", Value::Null).1.as_array().unwrap().len() > 25);
    assert_eq!(post("/api/catalogue/riscv-hybrid-module", b"").1["id"], "riscv-hybrid-module");
    assert_eq!(post("/api/catalogue/riscv-hybrid-module", b"").1["id"], "riscv-hybrid-module-2", "a second copy gets its own name");
    assert_eq!(post("/api/catalogue/nothing", b"").0, 404);
    // out as .sqc and back in
    let (c, _, file) = s.raw("GET", "/api/projects/riscv-hybrid-module/sqc", &host, "", b"");
    assert_eq!(c, 200);
    assert_eq!(post("/api/import", &file).1["id"], "riscv-hybrid-module-3");
    let p = s.call("GET", "/api/projects/riscv-hybrid-module-3", Value::Null).1;
    assert_eq!(p["about"]["origin"], "concept");
    let mut other: Value = serde_json::from_slice(&file).unwrap();
    other["process"]["stack"]["metal_tc_k"] = json!(12.0);
    assert_eq!(post("/api/import", other.to_string().as_bytes()).0, 409, "same process name with other contents");
    for bad in [&b""[..], b"{}", b"\xff\xfe", b"{\"format\":\"sansqrit-chip\",\"sqc_version\":\"9.0\"}"] { assert!((400..500).contains(&post("/api/import", bad).0)); }
    let with = |extra: Value| { let mut v = json!({ "design": p["design"] }); v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); v };
    let (c, r) = s.call("POST", "/api/emulate", with(json!({ "job": { "text": "qubit[2] q; bit[2] c; h q[0]; cx q[0], q[1]; c = measure q;", "shots": 200, "frames": true } })));
    assert_eq!(r["frames"].as_array().unwrap().len(), 3);
    let warm = s.call("POST", "/api/emulate", with(json!({ "temperature_k": 4.0, "job": { "text": "qubit[2] q; bit[2] c; h q[0]; cx q[0], q[1]; c = measure q;", "shots": 200 } }))).1;
    assert!(warm["qubits"][0]["noise"]["readout_error"].as_f64() > r["qubits"][0]["noise"]["readout_error"].as_f64(), "hot spins read out worse");
    assert!(c == 200 && r["outcome"]["fidelity"].as_f64().unwrap() > 0.5, "{r}");
    assert_eq!(s.call("POST", "/api/emulate", with(json!({ "job": { "text": "nonsense" } }))).0, 422);
    for (path, body) in [("qubits", json!({})), ("experiment", json!({ "kind": "t1", "shots": 50 })), ("warm", json!({})), ("control", json!({ "text": "q.x q0\nq.meas a0, q0" })), ("optics", json!({}))] { let (c, r) = s.call("POST", &format!("/api/{path}"), with(body)); assert_eq!(c, 200, "{path}: {r}"); }
    assert_eq!(s.call("POST", "/api/cooldown", json!({ "target_k": 0.02, "mass_kg": 10.0, "heat_w": 0.0 })).1["curve"]["reached"], true);
    assert_eq!(s.call("POST", "/api/cooldown", json!({ "target_k": 0.0, "mass_kg": 10.0, "heat_w": 0.0 })).0, 422);
    assert_eq!(s.call("POST", "/api/superconductor", json!({ "tc_k": 9.2, "lambda_nm": 85.0, "thickness_nm": 150.0, "field_t": 0.18, "er": 11.45, "f_hz": 6e9 })).0, 200);
}

#[test]
fn command_line() {
    let dir = folder("cli");
    let at = |n: &str| dir.join(n).to_str().unwrap().to_string();
    let run = |args: &[&str]| { let o = Command::new(EXE).args(args).output().unwrap(); (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)) };
    let (d, z) = (at("chip.json"), at("chip.zip"));
    assert_eq!(run(&["new", &d, "--shape", "chain", "-n", "2"]).0, 0);
    assert_eq!(run(&["new", &d, "--shape", "chain", "-n", "2"]).0, 2, "must not overwrite a design");
    assert_eq!(run(&["check", &d]).0, 0);
    let (c, text) = run(&["analyze", &d, "--json"]);
    assert!(c == 0 && serde_json::from_str::<Value>(&text).unwrap()["qubits"].as_array().unwrap().len() == 2);
    assert_eq!(run(&["export", &d, &z]).0, 0);
    let (c, text) = run(&["verify-package", &z]);
    assert_eq!(c, 0, "{text}");
    let pdk = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pdk/sansqrit-demo-al.json");
    assert_eq!(run(&["process", pdk]).0, 0);
    assert_eq!(run(&["check", &at("missing.json")]).0, 2);
    // .sqc: written, read, converted, emulated
    let q = at("chip.sqc");
    assert_eq!(run(&["convert", &d, &q]).0, 0);
    assert_eq!(run(&["convert", &q, &at("back.json")]).0, 0);
    assert_eq!(std::fs::read(at("back.json")).unwrap(), std::fs::read(&d).unwrap());
    let (c, text) = run(&["emulate", &q, "bell", "--shots", "300"]);
    assert!(c == 0 && text.contains("fidelity"), "{text}");
    assert_eq!(run(&["examples", "ibm-canary-5", "--out", dir.to_str().unwrap()]).0, 0);
    assert_eq!(run(&["check", &at("ibm-canary-5.sqc")]).0, 0);
    assert_eq!(run(&["examples", "missing"]).0, 2);
    assert!(run(&["library"]).1.contains("Quantum LED"));
    // the generated documents in docs/ must match this version
    for (args, file) in [(&["library"][..], "COMPONENTS.md"), (&["library", "--schema"][..], "sqc.schema.json")] {
        let text = std::fs::read_to_string(format!("{}/../../docs/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(run(args).1.trim() == text.replace("\r\n", "\n").trim(), "docs/{file} is out of date: write it again with sansqrit-chip {}", args.join(" "));
    }
    // a chip smaller than its own circuit must fail the check
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&d).unwrap()).unwrap();
    v["die"]["width"] = json!(1500.0);
    std::fs::write(at("bad.json"), v.to_string()).unwrap();
    assert_eq!(run(&["check", &at("bad.json")]).0, 1);
    let _ = std::fs::remove_dir_all(&dir);
}
