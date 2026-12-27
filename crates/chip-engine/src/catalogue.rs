//! Chips from around the world, rebuilt from published figures with the components of this program, and a few concept
//! chips. The real mask layouts are not public: qubit counts, connections and operating points follow the sources, the
//! shapes are ours. Every entry must pass all rule checks (tests/catalogue.rs).
use crate::templates::{self, Lattice};
use chip_core::sqc::{About, Fact, Sqc};
use chip_core::{Component, Design, Kind, Pdk, PinRef, Result, SystemPlan, Wire};
use serde::Serialize;

pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub organization: &'static str,
    pub year: u32,
    pub modality: &'static str,
    /// "reconstruction" or "concept".
    pub origin: &'static str,
    /// Qubits of the real device; for concepts, of this design.
    pub qubits: u32,
    pub summary: &'static str,
    /// (what, value, source)
    pub published: &'static [(&'static str, &'static str, &'static str)],
    pub differences: &'static [&'static str],
    build: fn(&'static str, &'static str) -> Result<Design>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Card { pub id: &'static str, pub name: &'static str, pub qubits: u32, pub about: About }

impl Entry {
    pub fn about(&self) -> About {
        About {
            summary: self.summary.into(), organization: self.organization.into(), year: self.year, modality: self.modality.into(), origin: self.origin.into(),
            published: self.published.iter().map(|f| Fact { what: f.0.into(), value: f.1.into(), source: f.2.into() }).collect(),
            differences: self.differences.iter().map(|s| s.to_string()).collect(),
        }
    }
    pub fn design(&self) -> Result<Design> { let d = (self.build)(self.id, self.name)?; d.validate()?; Ok(d) }
    pub fn file(&self) -> Result<Sqc> { Ok(self.wrap(self.design()?)) }
    /// The .sqc file for a design made by `design`.
    pub fn wrap(&self, d: Design) -> Sqc {
        let p = Pdk::bundled().into_iter().find(|p| p.id == d.process.id);
        Sqc::new(d, p, Some(self.about()))
    }
}
pub fn cards() -> Vec<Card> { ENTRIES.iter().map(|e| Card { id: e.id, name: e.name, qubits: e.qubits, about: e.about() }).collect() }
pub fn find(id: &str) -> Option<&'static Entry> { ENTRIES.iter().find(|e| e.id == id) }

// ── building blocks ─────────────────────────────────────────────────────────
struct Draw { d: Design }
impl Draw {
    fn hybrid(id: &str, name: &str, w: f64, h: f64, t: f64, b: f64) -> Draw {
        let mut d = Design::blank_hybrid(id, name, w, h);
        d.operating.stage_temperature_k = t;
        d.operating.magnetic_field_t = b;
        Draw { d }
    }
    fn put(&mut self, id: &str, kind: Kind, x: f64, y: f64, rot: i32, p: &[(&str, f64)]) {
        self.d.components.push(Component { id: id.into(), kind, x, y, rot, shape: None, params: p.iter().map(|(k, v)| (k.to_string(), *v)).collect() });
    }
    fn wire(&mut self, a: &str, b: &str) {
        let r = |s: &str| { let (c, p) = s.split_once('.').expect("component.pin"); PinRef { c: c.into(), p: p.into() } };
        self.d.wires.push(Wire { id: format!("w{}", self.d.wires.len() + 1), a: r(a), b: r(b), path: vec![] });
    }
    /// Bump pad with its line facing `rot`, wired to a pin.
    fn bump(&mut self, id: &str, x: f64, y: f64, rot: i32, to: &str) {
        self.put(id, Kind::Bump, x, y, rot, &[]);
        self.wire(&format!("{id}.c"), to);
    }
    /// Readout line with a resonator for a qubit whose readout pin points up at (x, y). Returns nothing; the feedline is 960 um above.
    fn readout(&mut self, n: &str, x: f64, y: f64, f: f64, qubit: &str) {
        let line = format!("F{n}");
        self.put(&line, Kind::Feedline, x + 330.0, y + 960.0, 0, &[("length", 800.0)]);
        self.put(&format!("R{n}"), Kind::Resonator, x + 385.0, y + 933.0, 0, &[("f_ghz", f)]);
        self.wire(&format!("{qubit}.ro"), &format!("R{n}.q"));
        self.bump(&format!("RI{n}"), x - 170.0, y + 960.0, 0, &format!("{line}.a"));
        self.bump(&format!("RO{n}"), x + 830.0, y + 960.0, 180, &format!("{line}.b"));
    }
}
fn sites(rows: &[&[usize]]) -> Vec<(usize, usize)> { rows.iter().enumerate().flat_map(|(r, c)| c.iter().map(move |c| (r, *c))).collect() }
fn full(rows: usize, cols: usize) -> Vec<(usize, usize)> { (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).collect() }
/// Long rows of qubits joined by single qubits every four columns.
fn heavy_hex(rows: usize, cols: usize, first: [usize; 2], drop: &[(usize, usize)]) -> Vec<(usize, usize)> {
    (0..2 * rows - 1).flat_map(|r| (0..cols).map(move |c| (r, c))).filter(|(r, c)| r % 2 == 0 || c % 4 == first[(r / 2) % 2]).filter(|s| !drop.contains(s)).collect()
}
fn plan(mut d: Design, physical_qubits: u64, wiring: &str, gate_error: f64, logical_error: f64) -> Design {
    d.system = Some(SystemPlan { physical_qubits, wiring: wiring.into(), gate_error, logical_error });
    d
}

fn ibm5(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &sites(&[&[1], &[0, 1, 2], &[1]]), false) }
fn falcon(id: &'static str, n: &'static str) -> Result<Design> {
    let row: &[usize] = &[0, 1, 2, 3, 4, 5, 6, 7, 8];
    templates::from_sites(id, n, &sites(&[&[0, 2, 6], row, &[0, 4, 8], row, &[2, 6, 8]]), false)
}
fn eagle(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &heavy_hex(7, 15, [0, 2], &[(0, 14), (12, 0)]), false) }
fn heron(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &heavy_hex(8, 16, [3, 1], &[]), true) }
fn nighthawk(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &full(10, 12), true) }
fn sycamore(id: &'static str, n: &'static str) -> Result<Design> {
    let s: [std::ops::RangeInclusive<usize>; 10] = [5..=6, 4..=7, 3..=8, 2..=9, 1..=9, 0..=8, 1..=7, 2..=6, 3..=5, 4..=4];
    templates::from_sites(id, n, &s.into_iter().enumerate().flat_map(|(r, c)| c.map(move |c| (r, c))).collect::<Vec<_>>(), true)
}
fn grid105(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &full(7, 15), true) }
fn garnet(id: &'static str, n: &'static str) -> Result<Design> { templates::from_sites(id, n, &full(4, 5), true) }
fn ten(id: &'static str, n: &'static str) -> Result<Design> { templates::lattice(id, n, Lattice::Chain, 10, true) }
fn hundred_thousand(id: &'static str, n: &'static str) -> Result<Design> { Ok(plan(nighthawk(id, n)?, 100_000, "cryo_cmos", 1e-3, 1e-10)) }

/// Two transmons with a tunable coupler and a direct wire that cancels it.
fn tunable_pair(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw { d: Design::blank(id, n, 5000.0, 4000.0) };
    for (q, r, x, f, fr) in [("Q1", "1", 1500.0, 5.0, 6.9), ("Q2", "2", 2900.0, 5.12, 7.1)] {
        w.put(q, Kind::Xmon, x, 1500.0, 0, &[("f01_ghz", f), ("tunable", 1.0)]);
        w.readout(r, x, 1500.0, fr, q);
        w.bump(&format!("D{r}"), x - 117.0, 1080.0, 90, &format!("{q}.drive"));
        w.bump(&format!("Z{r}"), x + 140.0, 1080.0, 90, &format!("{q}.flux"));
    }
    w.put("K1", Kind::Coupler, 2200.0, 1500.0, 0, &[]);
    w.wire("Q1.e", "K1.w");
    w.wire("K1.e", "Q2.w");
    w.bump("ZK", 2253.0, 1080.0, 90, "K1.flux");
    w.wire("Q1.s", "Q2.s");
    w.d.wires.last_mut().unwrap().path = vec![[1500.0, 800.0], [2900.0, 800.0]];
    Ok(w.d)
}
fn fluxonium(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 5500.0, 4000.0, 0.015, 0.0);
    for (q, r, x, ej, fr) in [("Q1", "1", 1500.0, 5.5, 6.9), ("Q2", "2", 3500.0, 6.0, 7.2)] {
        w.put(q, Kind::Fluxonium, x, 1500.0, 0, &[("ej_ghz", ej)]);
        w.readout(r, x + 12.0, 1500.0, fr, q);
        w.bump(&format!("D{r}"), x - 550.0, 1500.0, 0, &format!("{q}.drive"));
    }
    w.put("K1", Kind::Xmon, 2500.0, 1000.0, 0, &[("f01_ghz", 5.6)]);
    w.wire("Q1.se", "K1.w");
    w.wire("K1.e", "Q2.sw");
    w.bump("DK", 2383.0, 580.0, 90, "K1.drive");
    Ok(w.d)
}
fn cats(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 13_000.0, 4000.0, 0.015, 0.0);
    for i in 0..9 {
        let x = 1300.0 + 1250.0 * i as f64;
        let s = (i + 1).to_string();
        let fr = [6.7, 7.1, 6.8, 7.2, 6.9, 7.3, 7.0, 7.4, 6.75][i];
        if i % 2 == 0 {
            let q = format!("C{s}");
            w.put(&q, Kind::CatQubit, x, 1500.0, 0, &[]);
            w.readout(&s, x + 3.0, 1500.0, fr, &q);
            w.bump(&format!("D{s}"), x - 60.0, 1080.0, 90, &format!("{q}.drive"));
        } else {
            let q = format!("Q{s}");
            w.put(&q, Kind::Xmon, x, 1500.0, 0, &[("f01_ghz", 4.7 + 0.1 * (i / 2) as f64)]);
            w.readout(&s, x, 1500.0, fr, &q);
            w.bump(&format!("D{s}"), x - 117.0, 1080.0, 90, &format!("{q}.drive"));
        }
    }
    for i in 1..9 { let k = |i: usize| if i % 2 == 1 { format!("C{i}") } else { format!("Q{i}") }; w.wire(&format!("{}.e", k(i)), &format!("{}.w", k(i + 1))); }
    Ok(w.d)
}
fn spins(id: &'static str, n: &'static str, dots: f64, t: f64, b: f64, p: &[(&str, f64)]) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 4000.0, 3500.0, t, b);
    let mut q = vec![("dots", dots)];
    q.extend_from_slice(p);
    w.put("S1", Kind::SpinArray, 1500.0, 1200.0, 0, &q);
    w.readout("1", 1510.0, 1400.0, 6.5, "S1");
    w.bump("D1", 1410.0, 700.0, 90, "S1.drive");
    Ok(w.d)
}
fn tunnel_falls(id: &'static str, n: &'static str) -> Result<Design> { spins(id, n, 12.0, 0.02, 0.4, &[]) }
fn qutech(id: &'static str, n: &'static str) -> Result<Design> { spins(id, n, 6.0, 0.02, 0.4, &[]) }
fn hot_spins(id: &'static str, n: &'static str) -> Result<Design> { spins(id, n, 2.0, 1.1, 0.7, &[("valley_uev", 800.0)]) }
fn germanium(id: &'static str, n: &'static str) -> Result<Design> { spins(id, n, 4.0, 0.02, 0.65, &[("pitch_nm", 140.0), ("gradient_mt_nm", 0.5)]) }
fn donors(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 4000.0, 3500.0, 0.05, 1.33);
    w.put("P1", Kind::Donor, 1500.0, 1200.0, 0, &[]);
    w.readout("1", 1510.0, 1400.0, 6.5, "P1");
    w.bump("D1", 1440.0, 700.0, 90, "P1.drive");
    Ok(w.d)
}
fn spin_bus(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 5000.0, 3500.0, 0.02, 0.3);
    for (k, x, fr) in [("1", 1500.0, 6.5), ("2", 2900.0, 6.8)] {
        let q = format!("S{k}");
        w.put(&q, Kind::SpinArray, x, 1200.0, 0, &[("dots", 2.0)]);
        w.readout(k, x + 10.0, 1400.0, fr, &q);
        w.bump(&format!("D{k}"), x - 90.0, 700.0, 90, &format!("{q}.drive"));
    }
    w.wire("S1.e", "S2.w");
    Ok(w.d)
}
fn majorana(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 9000.0, 6500.0, 0.05, 2.0);
    for i in 0..8 {
        let (x, y) = (1500.0 + 1900.0 * (i % 4) as f64, 1200.0 + 2400.0 * (i / 4) as f64);
        let s = (i + 1).to_string();
        w.put(&format!("M{s}"), Kind::Tetron, x, y, 0, &[]);
        w.readout(&s, x + 20.0, y + 200.0, 6.3 + 0.1 * i as f64, &format!("M{s}"));
    }
    for i in [1, 2, 3, 5, 6, 7] { w.wire(&format!("M{i}.e"), &format!("M{}.w", i + 1)); }
    Ok(plan(w.d, 1_000_000, "cryo_cmos", 1e-3, 1e-12))
}
fn traps(id: &'static str, n: &'static str, count: usize, p: &[(&str, f64)], t: f64) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 1200.0 + count as f64 * 1200.0, 3000.0, t, 0.0004);
    for i in 0..count {
        let x = 1200.0 + 1200.0 * i as f64;
        w.put(&format!("I{}", i + 1), Kind::IonTrap, x, 1600.0, 0, p);
        w.put(&format!("L{}", i + 1), Kind::Launchpad, x, 480.0, 90, &[]);
        w.wire(&format!("L{}.c", i + 1), &format!("I{}.rf", i + 1));
        if i > 0 { w.wire(&format!("I{i}.b"), &format!("I{}.a", i + 1)); }
    }
    Ok(w.d)
}
fn h2(id: &'static str, n: &'static str) -> Result<Design> { traps(id, n, 4, &[("zones", 4.0), ("ions", 2.0), ("mass_u", 171.0), ("qubit_ghz", 12.643), ("rf_v", 180.0)], 12.6) }
fn helios(id: &'static str, n: &'static str) -> Result<Design> { traps(id, n, 7, &[("zones", 7.0), ("ions", 2.0), ("mass_u", 137.0), ("qubit_ghz", 8.038)], 40.0) }
fn atoms(id: &'static str, n: &'static str, c: f64, r: f64, p: &[(&str, f64)]) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 5000.0, 5000.0, 295.0, 0.0008);
    let mut q = vec![("columns", c), ("rows", r)];
    q.extend_from_slice(p);
    w.put("A1", Kind::AtomArray, 2500.0, 2500.0, 0, &q);
    Ok(w.d)
}
fn aquila(id: &'static str, n: &'static str) -> Result<Design> { atoms(id, n, 16.0, 16.0, &[]) }
fn caltech(id: &'static str, n: &'static str) -> Result<Design> { atoms(id, n, 78.0, 78.0, &[("spacing_um", 7.2)]) }
fn diamond(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 3000.0, 3000.0, 3.7, 0.04);
    w.put("N1", Kind::ColorCenter, 1200.0, 1600.0, 0, &[("nuclei", 9.0)]);
    w.put("L1", Kind::Launchpad, 1200.0, 480.0, 90, &[]);
    w.wire("L1.c", "N1.drive");
    w.put("G1", Kind::Grating, 1900.0, 1600.0, 180, &[("wavelength_nm", 637.0)]);
    w.wire("N1.opt", "G1.opt");
    Ok(w.d)
}
/// Rectangular mesh of interferometers with fibre couplers on the left and detectors on the right.
fn mesh(w: &mut Draw, columns: usize, pairs: usize, x0: f64, y0: f64) {
    for c in 0..columns { for r in 0..pairs { w.put(&format!("X{}_{}", c + 1, r + 1), Kind::Mzi, x0 + 640.0 * c as f64, y0 + 400.0 * r as f64, 0, &[("phase_deg", 30.0 + 40.0 * ((c + r) % 4) as f64), ("electro_optic", 1.0)]); } }
    for c in 1..columns { for r in 0..pairs {
        w.wire(&format!("X{}_{}.out1", c, r + 1), &format!("X{}_{}.in1", c + 1, r + 1));
        w.wire(&format!("X{}_{}.out2", c, r + 1), &format!("X{}_{}.in2", c + 1, r + 1));
    } }
}
fn ascella(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 6000.0, 4500.0, 4.0, 0.0);
    mesh(&mut w, 4, 3, 2000.0, 1500.0);
    for r in 0..3 {
        let y = 1500.0 + 400.0 * r as f64;
        w.put(&format!("E{}", r + 1), Kind::PhotonSource, 1300.0, y + 150.0, 0, &[("wavelength_nm", 925.0)]);
        w.wire(&format!("E{}.opt", r + 1), &format!("X1_{}.in1", r + 1));
        w.bump(&format!("B{}", r + 1), 700.0, y - 60.0, 0, &format!("E{}.bias", r + 1));
        for (k, dy) in [(1, 90.0), (2, -90.0)] {
            let s = format!("W{}{k}", r + 1);
            w.put(&s, Kind::Snspd, 4500.0, y + dy, 0, &[]);
            w.wire(&format!("X4_{}.out{k}", r + 1), &format!("{s}.opt"));
        }
    }
    Ok(w.d)
}
fn omega(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 5500.0, 4000.0, 2.5, 0.0);
    mesh(&mut w, 2, 4, 2400.0, 1200.0);
    for r in 0..4 {
        let y = 1200.0 + 400.0 * r as f64;
        w.put(&format!("G{}", r + 1), Kind::Grating, 900.0, y - 70.0, 0, &[]);
        w.put(&format!("O{}", r + 1), Kind::PairSource, 1500.0, y, 0, &[("pump_mw", 0.3)]);
        w.wire(&format!("G{}.opt", r + 1), &format!("O{}.in", r + 1));
        w.wire(&format!("O{}.opt", r + 1), &format!("X1_{}.in2", r + 1));
        w.put(&format!("W{}", r + 1), Kind::Snspd, 3900.0, y + 20.0, 0, &[]);
        w.wire(&format!("X2_{}.out1", r + 1), &format!("W{}.opt", r + 1));
    }
    Ok(w.d)
}
fn qled(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 3000.0, 3000.0, 20.0, 0.0);
    w.put("E1", Kind::PhotonSource, 1200.0, 1600.0, 0, &[("purcell", 1.0), ("splitting_uev", 0.3), ("background", 0.055)]);
    w.put("L1", Kind::Launchpad, 1200.0, 480.0, 90, &[]);
    w.wire("L1.c", "E1.bias");
    w.put("G1", Kind::Grating, 1900.0, 1600.0, 180, &[]);
    w.wire("E1.opt", "G1.opt");
    Ok(w.d)
}
fn transducer(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 4000.0, 4000.0, 0.015, 0.0);
    w.put("Q1", Kind::Xmon, 1500.0, 1500.0, 0, &[("f01_ghz", 5.1)]);
    w.readout("1", 1500.0, 1500.0, 7.0, "Q1");
    w.bump("D1", 1383.0, 1080.0, 90, "Q1.drive");
    w.put("Y1", Kind::Transducer, 2300.0, 1500.0, 0, &[("mech_ghz", 5.1), ("c_em", 1.0), ("c_om", 0.02)]);
    w.wire("Q1.e", "Y1.mw");
    w.put("G1", Kind::Grating, 2900.0, 1500.0, 180, &[]);
    w.wire("Y1.opt", "G1.opt");
    Ok(w.d)
}
/// Everything on one carrier: spins, controller, driver, digitizer, light link.
fn hybrid(id: &'static str, n: &'static str) -> Result<Design> {
    let mut w = Draw::hybrid(id, n, 11_000.0, 8500.0, 1.1, 0.5);
    w.put("U1", Kind::ControlCpu, 2200.0, 2000.0, 0, &[("clock_mhz", 200.0), ("cap_pf", 20.0)]);
    w.put("V1", Kind::PulseDriver, 5000.0, 2000.0, 0, &[("power_mw", 1.0)]);
    w.put("H1", Kind::Digitizer, 2200.0, 5460.0, 180, &[("power_mw", 3.0)]);
    w.wire("U1.bus", "V1.bus");
    w.wire("H1.bus", "U1.p1");
    w.bump("BH", 800.0, 2000.0, 0, "U1.host");
    for (k, x) in [("1", 6500.0), ("2", 7600.0)] {
        w.put(&format!("S{k}"), Kind::SpinArray, x, 4300.0, 0, &[("dots", 4.0), ("valley_uev", 800.0)]);
    }
    w.wire("S1.e", "S2.w");
    w.wire("V1.p1", "S1.drive");
    w.wire("V1.p2", "S2.drive");
    // both sensors share one readout line that ends in the digitizer
    w.put("F1", Kind::Feedline, 7400.0, 5460.0, 0, &[("length", 2600.0)]);
    for (k, x, f) in [("1", 6975.0, 6.6), ("2", 8075.0, 6.9)] {
        w.put(&format!("R{k}"), Kind::Resonator, x, 5433.0, 0, &[("f_ghz", f)]);
        w.wire(&format!("S{k}.ro"), &format!("R{k}.q"));
    }
    w.wire("F1.a", "H1.in");
    w.bump("BF", 9000.0, 5460.0, 180, "F1.b");
    // light link to the next module
    w.put("E1", Kind::PhotonSource, 8000.0, 1500.0, 0, &[]);
    w.bump("BE", 8000.0, 900.0, 90, "E1.bias");
    w.put("X1", Kind::Mzi, 8700.0, 1500.0, 0, &[("electro_optic", 1.0)]);
    w.put("W1", Kind::Snspd, 9500.0, 1700.0, 0, &[]);
    w.put("G1", Kind::Grating, 9500.0, 1300.0, 180, &[]);
    w.wire("E1.opt", "X1.in1");
    w.wire("X1.out1", "W1.opt");
    w.wire("X1.out2", "G1.opt");
    Ok(w.d)
}

const SHAPES: &str = "Qubit shapes, wiring, readout and process are this program's own. The original mask data is not public.";
const NO_COUPLERS: &str = "The tunable couplers between qubits are replaced by fixed bus lines. The example \"Tunable coupler pair\" shows a real coupler.";
const IBM: &str = "https://quantum.cloud.ibm.com/docs/en/guides/processor-types";
/// Earlier processor families, no longer in service.
const IBM_RETIRED: &str = "https://quantum.cloud.ibm.com/docs/en/guides/retired-qpus";
const WILLOW: &str = "https://quantumai.google/static/site-assets/downloads/willow-spec-sheet.pdf";

pub static ENTRIES: &[Entry] = &[
    Entry { id: "ibm-canary-5", name: "IBM 5-qubit chip", organization: "IBM", year: 2016, modality: "superconducting", origin: "reconstruction", qubits: 5, build: ibm5,
        summary: "The first kind of quantum chip offered over the cloud: one qubit in the centre, coupled to four neighbours. A good first chip to take apart.",
        published: &[("Processor family", "Canary, 5 to 16 qubits", IBM_RETIRED)], differences: &[SHAPES, "Fixed-frequency qubits in a plus-shaped layout."] },
    Entry { id: "ibm-falcon-27", name: "IBM Falcon", organization: "IBM", year: 2019, modality: "superconducting", origin: "reconstruction", qubits: 27, build: falcon,
        summary: "27 fixed-frequency qubits on two heavy hexagons. Few neighbours per qubit keep frequency collisions rare.",
        published: &[("Qubits", "27, heavy-hex", IBM_RETIRED)], differences: &[SHAPES] },
    Entry { id: "ibm-eagle-127", name: "IBM Eagle", organization: "IBM", year: 2021, modality: "superconducting", origin: "reconstruction", qubits: 127, build: eagle,
        summary: "The first gate-based processor above 100 qubits. Seven rows of qubits, joined by single qubits.",
        published: &[("Qubits", "127, heavy-hex", IBM_RETIRED)], differences: &[SHAPES, "IBM routes the control wiring on several stacked layers; here every line ends in a bump."] },
    Entry { id: "ibm-heron-156", name: "IBM Heron", organization: "IBM", year: 2024, modality: "superconducting", origin: "reconstruction", qubits: 156, build: heron,
        summary: "156 qubits on a heavy-hex lattice with 176 couplings and tunable couplers.",
        published: &[("Qubits", "156, heavy-hex", IBM), ("Couplers", "176", "https://newsroom.ibm.com/2025-11-12-ibm-delivers-new-quantum-processors,-software,-and-algorithm-breakthroughs-on-path-to-advantage-and-fault-tolerance")],
        differences: &[SHAPES, NO_COUPLERS, "Qubits are flux-tunable here so that gates can be switched without couplers."] },
    Entry { id: "ibm-nighthawk-120", name: "IBM Nighthawk", organization: "IBM", year: 2025, modality: "superconducting", origin: "reconstruction", qubits: 120, build: nighthawk,
        summary: "120 qubits on a square lattice, 10 by 12, with 218 couplings.",
        published: &[("Qubits", "120, square lattice", IBM), ("Couplers", "218", "https://newsroom.ibm.com/2025-11-12-ibm-delivers-new-quantum-processors,-software,-and-algorithm-breakthroughs-on-path-to-advantage-and-fault-tolerance")], differences: &[SHAPES, NO_COUPLERS] },
    Entry { id: "google-sycamore-54", name: "Google Sycamore", organization: "Google", year: 2019, modality: "superconducting", origin: "reconstruction", qubits: 54, build: sycamore,
        summary: "The diamond-shaped 54-qubit chip of the 2019 quantum supremacy experiment, of which 53 qubits worked.",
        published: &[("Qubits", "54, of which 53 used; 86 couplers", "https://www.nature.com/articles/s41586-019-1666-5")], differences: &[SHAPES, NO_COUPLERS] },
    Entry { id: "google-willow-105", name: "Google Willow", organization: "Google", year: 2024, modality: "superconducting", origin: "reconstruction", qubits: 105, build: grid105,
        summary: "105 qubits. The first chip on which a larger error-correcting code made fewer mistakes than a smaller one.",
        published: &[("Qubits", "105, 3.47 neighbours on average", WILLOW), ("T1", "68 us (error correction chip), 98 us (random circuit chip)", WILLOW), ("Single-qubit gate error", "0.035 %", WILLOW), ("CZ gate error", "0.33 %", WILLOW), ("Measurement error", "0.77 %", WILLOW), ("Error suppression per code step", "2.14", WILLOW), ("Correction cycle", "1.1 us", WILLOW)],
        differences: &[SHAPES, NO_COUPLERS, "Drawn as 7 rows of 15 (188 couplings). The real outline is a diamond with about 182."] },
    Entry { id: "zuchongzhi-3", name: "Zuchongzhi 3.0", organization: "USTC, China", year: 2024, modality: "superconducting", origin: "reconstruction", qubits: 105, build: grid105,
        summary: "105 qubits in 15 rows and 7 columns with 182 couplers, used for random circuit sampling.",
        published: &[("Qubits", "105, 182 couplers", "https://arxiv.org/abs/2412.11924"), ("T1 / T2", "72 us / 58 us", "https://arxiv.org/abs/2412.11924"), ("Fidelities", "99.90 % single-qubit, 99.62 % two-qubit, 99.18 % readout", "https://arxiv.org/abs/2412.11924")],
        differences: &[SHAPES, NO_COUPLERS, "Drawn as an upright grid with 188 couplings; the real grid is turned by 45 degrees."] },
    Entry { id: "iqm-garnet-20", name: "IQM Garnet", organization: "IQM, Finland", year: 2024, modality: "superconducting", origin: "reconstruction", qubits: 20, build: garnet,
        summary: "20 tunable qubits on a square lattice with tunable couplers.",
        published: &[("Qubits", "20, square lattice", "https://arxiv.org/abs/2408.12433"), ("Median two-qubit fidelity", "99.5 %", "https://arxiv.org/abs/2408.12433")], differences: &[SHAPES, NO_COUPLERS, "Drawn as a 4 by 5 rectangle; the real outline is a diamond."] },
    Entry { id: "ten-qubits", name: "10-qubit processor", organization: "USTC and Zhejiang University, China", year: 2017, modality: "superconducting", origin: "reconstruction", qubits: 10, build: ten,
        summary: "Ten tunable qubits, as in the 2017 record for entangled superconducting qubits. Small enough to understand every wire.",
        published: &[("Qubits", "10 around a bus resonator", "https://arxiv.org/abs/1703.10302"), ("Ten-qubit GHZ fidelity", "0.668", "https://arxiv.org/abs/1703.10302")],
        differences: &[SHAPES, "The real chip couples all ten qubits through one central resonator. Here each qubit couples to its neighbours in a row."] },
    Entry { id: "tunable-coupler-pair", name: "Tunable coupler pair", organization: "Concept after Google, IBM and others", year: 2018, modality: "superconducting", origin: "concept", qubits: 2, build: tunable_pair,
        summary: "Two qubits, a tunable coupler between them and a direct wire. At one coupler setting both paths cancel and the qubits no longer feel each other.",
        published: &[("Coupling scheme", "Yan et al. 2018", "https://arxiv.org/abs/1803.09813")], differences: &[] },
    Entry { id: "fluxonium-pair", name: "Fluxonium-transmon-fluxonium", organization: "MIT", year: 2023, modality: "superconducting", origin: "reconstruction", qubits: 2, build: fluxonium,
        summary: "Two fluxonium qubits with a transmon between them as coupler.",
        published: &[("CZ gate fidelity", "99.922 %", "https://arxiv.org/abs/2304.06087")], differences: &[SHAPES, "The transmon is fixed in frequency and wired through bus lines."] },
    Entry { id: "aws-ocelot", name: "AWS Ocelot", organization: "Amazon Web Services", year: 2025, modality: "superconducting", origin: "reconstruction", qubits: 9, build: cats,
        summary: "Five cat qubits store data and four transmons check them. Bit flips are suppressed inside each cat, so a simple line of qubits corrects the rest.",
        published: &[("Qubits", "5 cat data qubits, 4 ancilla transmons", "https://www.eurekalert.org/news-releases/1075254"), ("Bit-flip time", "about 1 s", "https://www.eurekalert.org/news-releases/1075254"), ("Logical error per cycle", "1.72 % at distance 3, 1.65 % at distance 5", "https://www.eurekalert.org/news-releases/1075254")],
        differences: &[SHAPES, "The original stacks two chips and has separate buffer circuits; here each cat is one block with its measured lifetime as input."] },
    Entry { id: "intel-tunnel-falls", name: "Intel Tunnel Falls", organization: "Intel", year: 2023, modality: "spin", origin: "reconstruction", qubits: 12, build: tunnel_falls,
        summary: "Twelve quantum dots in a row, made in an industrial 300 mm transistor line.",
        published: &[("Dots", "12, made on 300 mm wafers with EUV", "https://arxiv.org/abs/2410.16583")], differences: &[SHAPES, "One charge sensor instead of four."] },
    Entry { id: "qutech-six-spin", name: "Six-qubit silicon processor", organization: "QuTech, Netherlands", year: 2022, modality: "spin", origin: "reconstruction", qubits: 6, build: qutech,
        summary: "Six electron spins in silicon with a micromagnet for electrical control.",
        published: &[("Qubits", "6 in Si/SiGe", "https://arxiv.org/abs/2202.09252")], differences: &[SHAPES] },
    Entry { id: "germanium-four", name: "Four-qubit germanium processor", organization: "QuTech, Netherlands", year: 2021, modality: "spin", origin: "reconstruction", qubits: 4, build: germanium,
        summary: "Four hole spins in germanium. No magnet is needed because the holes respond to electric signals directly.",
        published: &[("Qubits", "2 by 2 hole spins, four-qubit GHZ state", "https://arxiv.org/abs/2009.04268")], differences: &[SHAPES, "Drawn as a row; the original is a square. The model is for electrons in silicon: the magnet gradient stands in for the spin-orbit drive."] },
    Entry { id: "hot-spins", name: "Hot silicon qubits", organization: "Concept after UNSW and QuTech", year: 2020, modality: "spin", origin: "concept", qubits: 2, build: hot_spins,
        summary: "Two spins at 1.1 K, where a simple helium refrigerator removes a thousand times more heat than at 20 mK.",
        published: &[("Operation above 1 K", "Yang et al. 2020", "https://arxiv.org/abs/1902.09126")], differences: &[] },
    Entry { id: "donor-pair", name: "Phosphorus donor processor", organization: "UNSW, Australia", year: 2022, modality: "spin", origin: "reconstruction", qubits: 2, build: donors,
        summary: "Two phosphorus nuclei implanted in silicon that share one electron.",
        published: &[("Fidelities", "99.95 % one-qubit, 99.37 % two-qubit, 98.95 % preparation and measurement", "https://arxiv.org/abs/2106.03082")], differences: &[SHAPES] },
    Entry { id: "spin-resonator-link", name: "Spins linked by a resonator", organization: "QuTech, Netherlands", year: 2023, modality: "spin", origin: "reconstruction", qubits: 2, build: spin_bus,
        summary: "Two silicon spin modules that talk through a superconducting line: a hybrid of two technologies.",
        published: &[("Distance", "250 um", "https://arxiv.org/abs/2310.16805"), ("Entangling time", "about 10 ns", "https://arxiv.org/abs/2310.16805")], differences: &[SHAPES, "The modules sit 1.4 mm apart here."] },
    Entry { id: "microsoft-majorana-1", name: "Microsoft Majorana 1", organization: "Microsoft", year: 2025, modality: "topological", origin: "reconstruction", qubits: 8, build: majorana,
        summary: "Eight tetrons: pairs of superconducting wires meant to hold Majorana states, with a plan for a million qubits. The physics is disputed and no working topological qubit has been shown.",
        published: &[("Topological gap", "20 to 60 ueV", "https://arxiv.org/abs/2207.02472"), ("Parity readout", "1 % error, signal up to 1 fF", "https://arxiv.org/abs/2401.09549"), ("Lifetimes of a tetron", "14.5 us and 12.4 ms", "https://arxiv.org/abs/2507.08795")],
        differences: &[SHAPES, "Eight tetrons in two rows. The numbers assume that the topological model holds."] },
    Entry { id: "quantinuum-h2", name: "Quantinuum H2", organization: "Quantinuum", year: 2023, modality: "ion", origin: "reconstruction", qubits: 32, build: h2,
        summary: "32 ytterbium ions that are carried between zones, so that any two can meet.",
        published: &[("Qubits", "32 in a racetrack trap", "https://arxiv.org/abs/2305.03828"), ("Two-qubit error", "0.184 %", "https://arxiv.org/abs/2305.03828"), ("Single-qubit error", "0.0025 %", "https://arxiv.org/abs/2305.03828")],
        differences: &[SHAPES, "A straight row of four trap sections instead of a closed ring. Real chips have several metal layers to feed the inner electrodes."] },
    Entry { id: "quantinuum-helios", name: "Quantinuum Helios", organization: "Quantinuum", year: 2025, modality: "ion", origin: "reconstruction", qubits: 98, build: helios,
        summary: "98 barium ions, stored in a ring and brought through a junction to eight gate zones.",
        published: &[("Qubits", "98 barium-137 ions", "https://arxiv.org/abs/2511.05465"), ("Two-qubit error", "0.079 %", "https://arxiv.org/abs/2511.05465"), ("Preparation and measurement error", "0.048 %", "https://arxiv.org/abs/2511.05465")],
        differences: &[SHAPES, "A straight row of seven sections; ring and junction are not drawn."] },
    Entry { id: "quera-aquila", name: "QuEra Aquila", organization: "QuEra", year: 2022, modality: "atom", origin: "reconstruction", qubits: 256, build: aquila,
        summary: "256 rubidium atoms held by laser beams. The atoms can be placed in any pattern.",
        published: &[("Atoms", "256, at least 4 um apart", "https://arxiv.org/abs/2306.11727"), ("Rabi frequency", "2.5 MHz", "https://arxiv.org/abs/2306.11727"), ("C6 / h", "862.69 GHz um^6", "https://arxiv.org/abs/2306.11727")], differences: &["The atoms need lasers, optics and a vacuum cell. The chip here is only a window with a matching trap pattern."] },
    Entry { id: "caltech-6100", name: "6100-atom array", organization: "Caltech", year: 2024, modality: "atom", origin: "reconstruction", qubits: 6100, build: caltech,
        summary: "The largest array of coherent atoms so far.",
        published: &[("Atoms", "more than 6100 in about 12000 sites", "https://arxiv.org/abs/2403.12021"), ("Coherence time", "12.6 s", "https://arxiv.org/abs/2403.12021")], differences: &["A square of 78 by 78 occupied sites. The model uses rubidium values; the experiment used caesium."] },
    Entry { id: "diamond-register", name: "10-qubit diamond register", organization: "QuTech, Netherlands", year: 2019, modality: "defect", origin: "reconstruction", qubits: 10, build: diamond,
        summary: "One electron spin of a diamond defect controls nine nuclear spins around it.",
        published: &[("Qubits", "10: one electron and nine nuclei", "https://arxiv.org/abs/1905.02094"), ("Single-qubit coherence", "up to 63 s", "https://arxiv.org/abs/1905.02094")], differences: &[SHAPES, "The original collects light with a lens in the diamond, not with a waveguide."] },
    Entry { id: "quandela-ascella", name: "Quandela Ascella", organization: "Quandela, France", year: 2023, modality: "photonic", origin: "reconstruction", qubits: 6, build: ascella,
        summary: "Single photons from quantum dots pass through a mesh of interferometers into superconducting detectors.",
        published: &[("Gate fidelities", "99.6 % one-qubit, 93.8 % two-qubit, 86 % three-qubit", "https://arxiv.org/abs/2306.00874"), ("Largest run", "6 photons", "https://arxiv.org/abs/2306.00874")], differences: &[SHAPES, "The original uses one source, a photon router and separate detectors. Here three sources and all detectors share the chip, and neighbouring rows are not mixed."] },
    Entry { id: "psiquantum-omega", name: "PsiQuantum Omega", organization: "PsiQuantum", year: 2025, modality: "photonic", origin: "reconstruction", qubits: 4, build: omega,
        summary: "Photon pair sources, interferometers and nanowire detectors made in a commercial silicon line, cooled to about 2 to 4 K.",
        published: &[("Preparation and measurement", "99.98 %", "https://www.psiquantum.com/technology"), ("Two-qubit fusion fidelity", "above 99 %", "https://www.psiquantum.com/technology"), ("Temperature", "2 to 4 K", "https://www.psiquantum.com/technology")], differences: &[SHAPES, "The original shifts phases with barium titanate, which the demonstration process does not have. The model assumes such a film; the mask shows ordinary electrodes."] },
    Entry { id: "quantum-led", name: "Entangled-light LED", organization: "Toshiba and Cambridge, UK", year: 2018, modality: "photonic", origin: "reconstruction", qubits: 0, build: qled,
        summary: "A light-emitting diode whose quantum dot sends out pairs of entangled photons at a telecom wavelength.",
        published: &[("Entanglement fidelity", "87 %", "https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408"), ("g2(0)", "0.11", "https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408"), ("Highest temperature", "93 K", "https://pmc.ncbi.nlm.nih.gov/articles/PMC5830408")], differences: &[SHAPES, "The splitting of 0.3 µeV is chosen so that the model gives the published fidelity; dots vary widely."] },
    Entry { id: "microwave-optical-link", name: "Qubit-to-light converter", organization: "Caltech", year: 2020, modality: "photonic", origin: "reconstruction", qubits: 1, build: transducer,
        summary: "A transmon whose excitation is turned into a photon in an optical fibre, through a vibrating beam.",
        published: &[("Conversion from a transmon", "shown with single excitations", "https://arxiv.org/abs/2004.04838")], differences: &[SHAPES] },
    Entry { id: "riscv-hybrid-module", name: "RISC-V hybrid module", organization: "Concept", year: 2025, modality: "hybrid", origin: "concept", qubits: 8, build: hybrid,
        summary: "Everything in one package at 1.1 K: eight silicon spins, a RISC-V processor, pulse driver and digitizer, and a light link to the next module.",
        published: &[("First RISC-V processor at 4.2 K", "40 nm logic cells that run up to 740 MHz", "https://repository.tudelft.nl/record/uuid:850b5202-cc33-4008-8996-b5f93a522381"), ("Cryogenic driver", "below 2 mW per qubit", "https://spectrum.ieee.org/google-team-builds-circuit-to-solve-one-of-quantum-computings-biggest-problems")], differences: &["No published device combines all of these parts."] },
    Entry { id: "hundred-thousand", name: "100,000-qubit system", organization: "Concept", year: 2033, modality: "superconducting", origin: "concept", qubits: 100_000, build: hundred_thousand,
        summary: "One 120-qubit tile and the plan for the 834 chips around it: wiring, heat, refrigerators, error correction and logical qubits.",
        published: &[("Goal of 100,000 qubits by 2033", "IBM with the Universities of Tokyo and Chicago", "https://newsroom.ibm.com/2023-05-21-IBM-Launches-100-Million-Partnership-with-Global-Universities-to-Develop-Novel-Technologies-Towards-a-100,000-Qubit-Quantum-Centric-Supercomputer")],
        differences: &["No such machine exists. The links between chips are not modelled."] },
];
