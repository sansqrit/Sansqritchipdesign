//! Closed-form and small numerical models for technologies other than transmons. Inputs are the drawn sizes and the
//! operating conditions; sources for every formula and constant are in docs/PHYSICS.md. They are planning estimates.
use crate::system::bose;
use crate::{math, E, H, HBAR, KB, PI};
use serde::Serialize;

pub const ME: f64 = 9.1093837e-31;
pub const AMU: f64 = 1.66053907e-27;
pub const EPS0: f64 = 8.8541878e-12;
pub const C: f64 = 299_792_458.0;
/// Electron spin precession for g = 2, Hz per tesla.
pub const GE: f64 = 27.99e9;

#[derive(Debug, Clone, Serialize)]
pub struct Value {
    pub label: &'static str,
    pub value: f64,
    pub unit: &'static str,
}
#[derive(Debug, Clone, Serialize)]
pub struct Limit {
    pub name: &'static str,
    pub limit_s: f64,
}
/// What the rest of the program needs to know about a qubit of any kind.
#[derive(Debug, Clone, Serialize)]
pub struct Model {
    pub f_hz: f64,
    pub t1_s: f64,
    /// Decay of a free evolution, slow noise included.
    pub t2_star_s: f64,
    /// With an echo pulse, or continuous decoupling where that is how the qubit is always used.
    pub t2_s: f64,
    pub gate1_s: f64,
    pub gate1_error: f64,
    pub gate2_s: f64,
    pub gate2_error: f64,
    pub readout_s: f64,
    pub readout_error: f64,
    pub excited: f64,
    pub limits: Vec<Limit>,
    pub values: Vec<Value>,
    pub notes: Vec<String>,
}
fn v(label: &'static str, value: f64, unit: &'static str) -> Value { Value { label, value, unit } }

/// Average infidelity that relaxation and dephasing add to an operation on `n` qubits, first order in t.
pub fn idle_error(t: f64, t1: f64, t2: f64, n: u32) -> f64 {
    let g1 = 1.0 / t1;
    let gp = (1.0 / t2 - 0.5 / t1).max(0.0);
    let d = 2f64.powi(n as i32);
    (d / (2.0 * (d + 1.0)) * t * n as f64 * (g1 + gp)).min(1.0 - 1.0 / d)
}

// ── fluxonium ───────────────────────────────────────────────────────────────
/// Energies (Hz) above the ground state and |<0|phi|1>|, |<0|n|1>|, at external flux `phi_ext` in flux quanta.
pub fn fluxonium(ej: f64, ec: f64, el: f64, phi_ext: f64) -> (Vec<f64>, f64, f64) {
    const N: usize = 90;
    let osc = (8.0 * ec * el).sqrt();
    let zpf = (8.0 * ec / el).powf(0.25) / 2f64.sqrt();
    // cos(phi) in the oscillator basis through the eigenvectors of phi itself
    let mut phi = vec![vec![0.0; N]; N];
    for i in 1..N {
        phi[i][i - 1] = zpf * (i as f64).sqrt();
        phi[i - 1][i] = phi[i][i - 1];
    }
    let (x, u) = math::eigh(phi.clone());
    let mut h = vec![vec![0.0; N]; N];
    let c: Vec<f64> = x.iter().map(|p| ej * (p - 2.0 * PI * phi_ext).cos()).collect();
    for i in 0..N {
        for j in 0..=i {
            let s: f64 = (0..N).map(|k| u[k][i] * u[k][j] * c[k]).sum();
            h[i][j] = -s;
            h[j][i] = -s;
        }
        h[i][i] += osc * (i as f64 + 0.5);
    }
    let (e, w) = math::eigh(h);
    let el_phi: f64 = (0..N).map(|i| (0..N).map(|j| w[0][i] * phi[i][j] * w[1][j]).sum::<f64>()).sum();
    // <0|n|1> = (E1 - E0) <0|phi|1> / (8 EC)
    let n01 = (e[1] - e[0]) * el_phi / (8.0 * ec);
    (e.iter().take(5).map(|q| q - e[0]).collect(), el_phi.abs(), n01.abs())
}
#[allow(clippy::too_many_arguments)]
pub fn fluxonium_model(ej: f64, ec: f64, el: f64, tan: f64, flux_noise: f64, xqp: f64, t: f64) -> Model {
    let (e, phi01, n01) = fluxonium(ej, ec, el, 0.5);
    let f = e[1];
    let alpha = e[2] - 2.0 * e[1];
    // capacitive loss: Gamma = hbar w^2 / (4 EC) tan |phi01|^2 coth
    let w = 2.0 * PI * f;
    let coth = 1.0 + 2.0 * bose(f, t);
    let diel = HBAR * w * w / (4.0 * ec * H) * tan * phi01 * phi01 * coth;
    // quasiparticles in the array act as an inductive loss: Gamma = (EL/hbar) phi01^2 x_qp-weighted conductance
    let gap = 1.764 * KB * 1.2;
    let qp = el * H / HBAR * phi01 * phi01 * xqp * (2.0 * gap / (H * f)).sqrt() / PI * coth.min(10.0);
    let g1 = diel + qp;
    let f2 = |x: f64| fluxonium(ej, ec, el, 0.5 + x).0[1];
    let curv = 2.0 * (f2(1e-3) - f) / 1e-6;
    let slow = 2.0 * PI * curv.abs() * flux_noise * flux_noise * 10.0;
    let t1 = 1.0 / g1;
    let t2 = 1.0 / (0.5 * g1 + 1.0 / 1e-3);
    let t2s = 1.0 / (1.0 / t2 + slow);
    let (g1t, g2t) = (30e-9, 100e-9);
    Model {
        f_hz: f, t1_s: t1, t2_star_s: t2s, t2_s: t2, gate1_s: g1t, gate1_error: idle_error(g1t, t1, t2, 1) + 2e-5, gate2_s: g2t, gate2_error: idle_error(g2t, t1, t2, 2) + 3e-4,
        readout_s: 600e-9, readout_error: 0.01 + 0.25 * 600e-9 / t1, excited: 1.0 / (1.0 + (H * f / (KB * t)).exp()),
        limits: vec![Limit { name: "Dielectric and surface loss", limit_s: 1.0 / diel }, Limit { name: "Quasiparticles in the array", limit_s: 1.0 / qp }, Limit { name: "Flux noise at half a flux quantum", limit_s: 1.0 / slow.max(1e-3) }],
        values: vec![v("Anharmonicity", alpha, "Hz"), v("EC", ec, "Hz"), v("EJ", ej, "Hz"), v("EL", el, "Hz"), v("Charge matrix element", n01, ""), v("Phase matrix element", phi01, "")],
        notes: if H * f < KB * t { vec!["The qubit frequency lies below the thermal energy, so it needs an active reset before every run.".into()] } else { vec![] },
    }
}

// ── cat qubit ───────────────────────────────────────────────────────────────
/// Bit flips fall as exp(-2 n), phase flips rise as n. `kappa2` is the two-photon loss rate in 1/s.
pub fn cat_model(f: f64, n: f64, t1: f64, kappa2: f64, t: f64) -> Model {
    let k1 = 1.0 / t1;
    let nth = bose(f, t);
    // dephasing of the storage that the two-photon loss has to correct
    let kphi = 1.0 / 500e-6;
    let bit = (k1 * (1.0 + 2.0 * nth) + kphi) * 2.0 * n * (-2.0 * n).exp() + 0.5;
    let phase = 2.0 * n * k1 * (1.0 + 2.0 * nth);
    let gate = 1.0 / (n * kappa2).max(1.0) * 10.0;
    let g2 = 500e-9;
    let mut notes = vec!["Error correction with cat qubits only has to fix phase flips, so a line of qubits can replace a square.".to_string()];
    if n * kappa2 < 10.0 * k1 { notes.push("The two-photon loss is too weak against the single-photon loss; the state is not held.".into()); }
    Model {
        f_hz: f, t1_s: 2.0 / bit, t2_star_s: 1.0 / phase, t2_s: 1.0 / phase, gate1_s: gate, gate1_error: 0.5 * phase * gate, gate2_s: g2, gate2_error: 0.75 * phase * g2 + 0.01, readout_s: 2e-6, readout_error: 0.02, excited: 0.0,
        limits: vec![Limit { name: "Bit flips", limit_s: 1.0 / bit }, Limit { name: "Phase flips", limit_s: 1.0 / phase }],
        values: vec![v("Mean photons", n, ""), v("Noise bias", phase / bit, ""), v("Two-photon to single-photon loss", kappa2 / k1, "")],
        notes,
    }
}

// ── spins in silicon ────────────────────────────────────────────────────────
pub struct Spin { pub b: f64, pub t: f64, pub si29: f64, pub pitch: f64, pub gradient: f64, pub drive_v: f64, pub exchange: f64, pub valley: f64 }
pub fn spin_model(s: &Spin) -> Model {
    let f = GE * s.b.max(1e-6);
    let m = 0.19 * ME;
    let w0 = 2e-3 * E / HBAR;
    let k = m * w0 * w0;
    // nuclear field: about 1 us in natural silicon, falling with the square root of the 29Si content
    let nuclear = 1e-6 * (46700.0 / s.si29).sqrt();
    // charge noise moves the dot in the stray gradient, taken as a tenth of the driving gradient
    let dx = E * (6e-6 / s.pitch) / k;
    let sigma = GE * 0.1 * s.gradient * 1e6 * dx;
    let charge = if sigma > 0.0 { 1.0 / (2f64.sqrt() * PI * sigma) } else { f64::INFINITY };
    let t2s = 1.0 / ((1.0 / nuclear).powi(2) + (1.0 / charge).powi(2)).sqrt();
    // phonons: about 1 s at 20 GHz when cold, two-phonon processes T^9 fitted to 2.8 ms at 1.1 K
    let direct = (f / 20e9).powi(5).max(1e-3) * (1.0 + 2.0 * bose(f, s.t));
    let raman = 357.0 * (s.t / 1.1).powi(9);
    let t1 = 1.0 / (direct + raman);
    let t2 = (10.0 * t2s).min(2.0 * t1);
    let e_ac = 0.1 * s.drive_v / 1e-7;
    let amp = E * e_ac / k;
    let rabi = GE * s.gradient * 1e6 * amp / 2.0;
    let mut notes = vec![];
    let (gate1, err1) = if rabi > 1e3 { let g = 0.5 / rabi; (g, idle_error(g, t1, t2, 1) + (g / t2s).powi(2) / 6.0 + 1e-4) } else { notes.push("Without a magnet gradient the spin needs a microwave line beside it; 1 us is assumed for a flip.".into()); (1e-6, idle_error(1e-6, t1, t2, 1) + 1e-4) };
    let gate2 = 0.5 / s.exchange;
    // exchange follows barrier voltage noise, about 0.3 % of J
    let err2 = idle_error(gate2, t1, t2, 2) + 0.4 * (2.0 * PI * 0.003 * s.exchange * gate2).powi(2) + 0.4 * (gate2 / t2s).powi(2) + 1e-3;
    // the readout compares two levels split by the valley energy; electrons stay near 100 mK even on a colder plate
    let te = (s.t * s.t + 0.1 * 0.1).sqrt();
    let blur = (-s.valley * E / (2.0 * KB * te)).exp();
    if blur > 0.1 { notes.push("The valley splitting is comparable to the thermal energy, so spin readout blurs. Cool down or choose a better heterostructure.".into()); }
    if s.b < 0.02 { notes.push("Spins need a magnetic field. Set about 0.3 to 0.5 T under Operating conditions.".into()); }
    Model {
        f_hz: f, t1_s: t1, t2_star_s: t2s, t2_s: t2, gate1_s: gate1, gate1_error: err1.min(0.5), gate2_s: gate2, gate2_error: err2.min(0.75), readout_s: 10e-6, readout_error: (0.01 + 0.5 * blur).min(0.5), excited: 1.0 / (1.0 + (H * f / (KB * te)).exp()),
        limits: vec![Limit { name: "Nuclear spins", limit_s: nuclear }, Limit { name: "Charge noise in the magnet gradient", limit_s: charge.min(1e3) }, Limit { name: "Phonons", limit_s: t1 }],
        values: vec![v("Rabi frequency", rabi, "Hz"), v("Exchange", s.exchange, "Hz"), v("Zeeman splitting", H * f / E, "eV"), v("Thermal energy", KB * te / E, "eV")],
        notes,
    }
}
/// Phosphorus-31 nuclei with a shared electron.
pub fn donor_model(b: f64, t: f64, si29: f64, gate: f64) -> Model {
    let (gp, a) = (17.235e6, 117.53e6);
    let f = (gp * b + a / 2.0).abs();
    // electron: 270 us free, 0.55 s decoupled at 800 ppm; nucleus: 600 ms free, 30 s decoupled when ionised
    let purity = (800.0 / si29).sqrt();
    let t1e = 1.0 / (1.0 / 10.0 * (b / 1.5).powi(4).max(1e-3) * (1.0 + 2.0 * bose(GE * b.max(1e-3), t)) + 2e2 * (t / 1.5).powi(9));
    let t2s = 0.6 * purity.min(1.5);
    let t2 = (30.0 * purity.min(1.5)).min(50.0 * t1e);
    let g2 = 2e-6;
    let mut notes = vec!["The nuclei are the qubits; the electron they share carries the two-qubit gate and the readout.".to_string()];
    if b < 0.1 { notes.push("Donor spins need a magnetic field, usually 1 to 1.5 T.".into()); }
    Model {
        f_hz: f, t1_s: 1e3, t2_star_s: t2s, t2_s: t2, gate1_s: gate, gate1_error: idle_error(gate, 1e3, t2s, 1) + 5e-4, gate2_s: g2, gate2_error: 6e-3 + idle_error(g2, t1e, 270e-6 * purity, 2), readout_s: 20e-3, readout_error: 0.01 + 0.5 * (-GE * b * H / (2.0 * KB * (t * t + 0.01).sqrt())).exp().min(0.98), excited: 0.5,
        limits: vec![Limit { name: "Residual nuclear spins (free evolution)", limit_s: t2s }, Limit { name: "Electron relaxation", limit_s: t1e }],
        values: vec![v("Hyperfine coupling", a, "Hz"), v("Electron frequency", GE * b, "Hz"), v("Electron free coherence", 270e-6 * purity, "s")],
        notes,
    }
}

// ── topological ─────────────────────────────────────────────────────────────
pub fn tetron_model(len: f64, gap_ev: f64, xi: f64, dcq: f64, t: f64) -> Model {
    let te = (t * t + 0.03 * 0.03).sqrt();
    let split = gap_ev * (-len / xi).exp();
    let hybrid = H / (split * E);
    let poison = 1.0 / (1e8 * (-gap_ev * E / (KB * te)).exp() + 10.0);
    let t2 = 1.0 / (1.0 / hybrid + 1.0 / poison);
    // integration until the capacitance signal stands out; 1 fF gives about 1 % in 1 us
    let readout = 1e-6 / (dcq / 1e-15).powi(2);
    Model {
        f_hz: split * E / H, t1_s: poison, t2_star_s: t2, t2_s: t2, gate1_s: 2.0 * readout, gate1_error: (0.01 + idle_error(2.0 * readout, poison, t2, 1)).min(0.5), gate2_s: 3.0 * readout, gate2_error: (0.03 + idle_error(3.0 * readout, poison, t2, 2)).min(0.75), readout_s: readout, readout_error: (0.01 + 0.25 * readout / poison).min(0.5), excited: 0.5,
        limits: vec![Limit { name: "Overlap of the end states", limit_s: hybrid }, Limit { name: "Stray quasiparticles", limit_s: poison }],
        values: vec![v("Splitting of the end states", split, "eV"), v("Gap over thermal energy", gap_ev * E / (KB * te), ""), v("Capacitance signal", dcq, "F")],
        notes: vec!["Gates are sequences of parity measurements. Whether published devices host Majorana states is disputed, and no topological qubit has been demonstrated; these numbers show what the model predicts if the physics holds.".into()],
    }
}

// ── trapped ions ────────────────────────────────────────────────────────────
/// Potential of a strip a..b at 1 V in an otherwise grounded plane, and its gradient, at (x, y).
fn strip_field(a: f64, b: f64, x: f64, y: f64) -> [f64; 2] {
    let g = |c: f64| { let u = c - x; let d = u * u + y * y; [-y / d, -u / d] };
    let (p, q) = (g(b), g(a));
    [(p[0] - q[0]) / PI, (p[1] - q[1]) / PI]
}
pub struct Trap { pub rail: (f64, f64), pub height: f64, pub mass: f64, pub v: f64, pub f_rf: f64, pub f_qubit: f64, pub gate: f64, pub t: f64 }
#[derive(Debug, Clone, Serialize)]
pub struct TrapField { pub height_m: f64, pub radial_hz: f64, pub mathieu_q: f64, pub depth_ev: f64 }
/// Pseudopotential of two rails at distances rail.0..rail.1 on both sides of the axis. SI units.
pub fn trap_field(s: &Trap) -> TrapField {
    let w = 2.0 * PI * s.f_rf;
    let m = s.mass * AMU;
    let field = |x: f64, y: f64| { let (p, q) = (strip_field(s.rail.0, s.rail.1, x, y), strip_field(-s.rail.1, -s.rail.0, x, y)); [s.v * (p[0] + q[0]), s.v * (p[1] + q[1])] };
    let psi = |x: f64, y: f64| { let e = field(x, y); E * E * (e[0] * e[0] + e[1] * e[1]) / (4.0 * m * w * w) };
    let ey = |y: f64| field(0.0, y)[1];
    let h = math::bisect(s.height * 0.3, s.height * 3.0, ey).unwrap_or(s.height);
    let d = h * 1e-3;
    let curv = (psi(0.0, h + d) + psi(0.0, h - d) - 2.0 * psi(0.0, h)) / (d * d);
    let wr = (curv / m).max(0.0).sqrt();
    let depth = (1..400).map(|i| psi(0.0, h * (1.0 + 0.05 * i as f64))).fold(0.0, f64::max) / E;
    TrapField { height_m: h, radial_hz: wr / (2.0 * PI), mathieu_q: 2.0 * 2f64.sqrt() * wr / w, depth_ev: depth }
}
pub fn ion_model(s: &Trap) -> (Model, TrapField) {
    let f = trap_field(s);
    // electric noise of trap surfaces: d^-4, 1/f, and about a hundred times lower when cold
    let axial = (f.radial_hz / 3.0).max(1e3);
    let cold = 0.01 + 0.99 * (s.t / 300.0).min(1.2).powf(1.5);
    let se = 1e-11 * (40e-6 / f.height_m).powi(4) * 1e6 / axial * cold;
    let heat = E * E * se / (4.0 * s.mass * AMU * HBAR * 2.0 * PI * axial);
    let t2 = 10.0;
    let e2 = 4e-4 + heat * s.gate / 2.0 + idle_error(s.gate, 1e6, t2, 2);
    let mut notes = vec!["The ions float in vacuum above the chip. Lasers, vacuum chamber and imaging are not part of the chip layout.".to_string()];
    if f.mathieu_q > 0.7 { notes.push(format!("Mathieu q is {:.2}: ions become unstable near 0.9. Lower the RF voltage or raise its frequency.", f.mathieu_q)); }
    if f.depth_ev < 0.03 { notes.push(format!("The trap is only {:.0} meV deep, so hot ions escape. Raise the RF voltage.", f.depth_ev * 1e3)); }
    (Model {
        f_hz: s.f_qubit, t1_s: 1e6, t2_star_s: 0.5, t2_s: t2, gate1_s: 5e-6, gate1_error: 3e-5, gate2_s: s.gate, gate2_error: e2.min(0.75), readout_s: 100e-6, readout_error: 5e-4, excited: 0.0,
        limits: vec![Limit { name: "Magnetic field noise (free evolution)", limit_s: 0.5 }, Limit { name: "Heating by one quantum of motion", limit_s: 1.0 / heat }],
        values: vec![v("Ion height", f.height_m, "m"), v("Radial trap frequency", f.radial_hz, "Hz"), v("Mathieu q", f.mathieu_q, ""), v("Trap depth", f.depth_ev, "eV"), v("Heating rate", heat, "quanta/s")],
        notes,
    }, f)
}

// ── neutral atoms ───────────────────────────────────────────────────────────
/// `c6` in Hz m^6, `rabi` in Hz.
pub fn atom_model(spacing: f64, rabi: f64, c6: f64, t_atom: f64, t: f64) -> Model {
    let blockade = (c6 / rabi).powf(1.0 / 6.0);
    let vdw = c6 / spacing.powi(6);
    // 70S rubidium: 370 us from spontaneous decay, shortened by black-body light
    let life = 1.0 / (1.0 / 370e-6 + 1.0 / 220e-6 * (t / 300.0));
    let gate = 7.6 / (2.0 * PI * rabi);
    let e2 = 0.5 * gate / life + 0.5 * (rabi / vdw).powi(2) + 1e-3 + 0.5 * (gate * (KB * t_atom / (86.909 * AMU)).sqrt() * 2.0 * PI / 390e-9 * 0.1).powi(2);
    let t2s = 0.97 * 2.0 * HBAR / (3.8e-4 * KB * t_atom);
    let mut notes = vec!["Atoms are held by lasers in vacuum above the window. The chip pattern marks the trap sites; the tweezers come from outside.".to_string()];
    if spacing > blockade { notes.push(format!("Neighbours are {:.1} um apart, beyond the blockade radius of {:.1} um. Move them closer for two-qubit gates.", spacing * 1e6, blockade * 1e6)); }
    Model {
        f_hz: 6.834_682_611e9, t1_s: 4.0, t2_star_s: t2s, t2_s: 1.5, gate1_s: 1e-6, gate1_error: 3e-4, gate2_s: gate, gate2_error: e2.min(0.75), readout_s: 5e-3, readout_error: 2e-3, excited: 0.0,
        limits: vec![Limit { name: "Trap light and atom temperature (free evolution)", limit_s: t2s }, Limit { name: "Rydberg state lifetime", limit_s: life }],
        values: vec![v("Blockade radius", blockade, "m"), v("Neighbour interaction", vdw, "Hz"), v("Interaction / Rabi frequency", vdw / rabi, "")],
        notes,
    }
}

// ── nitrogen vacancy ────────────────────────────────────────────────────────
pub fn nv_model(b: f64, t: f64, c13: f64, collection: f64) -> Model {
    let f = 2.87e9 - GE * b.min(0.09);
    // Jarmola et al. 2012: sample constant, resonant 73 meV phonons, T^5
    let g1 = 1e-2 + 2.1e3 / ((0.073 * E / (KB * t)).exp() - 1.0) + 2.2e-11 * t.powi(5);
    let t1 = 1.0 / g1;
    let echo = 0.6e-3 * (1.1 / c13).min(5.0);
    let t2 = echo.min(0.5 * t1);
    let t2s = (1.5e-6 * 1.1 / c13).min(t2);
    let cold = t < 10.0;
    // room temperature: spin-dependent brightness only, so many repetitions; cold: resonant single-shot readout
    let photons = if cold { 60.0 * collection } else { 0.03 * collection };
    let err = if cold { 0.5 * (-photons).exp() + 0.01 } else { (0.5 - 0.3 * photons.sqrt() * 0.3).max(0.35) };
    let mut notes = vec![];
    if !cold { notes.push("At this temperature one readout tells very little; experiments average many runs. Below 10 K a single shot is enough.".into()); }
    Model {
        f_hz: f, t1_s: t1, t2_star_s: t2s, t2_s: t2, gate1_s: 50e-9, gate1_error: 1e-3 + idle_error(50e-9, t1, t2, 1), gate2_s: 300e-6, gate2_error: 0.01 + idle_error(300e-6, t1, t2 * 20.0, 2), readout_s: if cold { 10e-6 } else { 300e-9 }, readout_error: err, excited: 0.02,
        limits: vec![Limit { name: "Carbon-13 spins (free evolution)", limit_s: t2s }, Limit { name: "Carbon-13 spins (echo)", limit_s: echo }, Limit { name: "Lattice vibrations", limit_s: t1 }],
        values: vec![v("Zero-field splitting", 2.87e9, "Hz"), v("Detected photons per readout", photons, ""), v("Light usable for links (zero-phonon line)", if cold { 0.03 } else { 0.0 }, "")],
        notes,
    }
}

// ── photonics ───────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Default, Serialize)]
pub struct Part { pub values: Vec<Value>, pub notes: Vec<String>, pub efficiency: f64, pub power_w: f64 }

#[allow(clippy::too_many_arguments)]
pub fn quantum_led(wavelength: f64, lifetime: f64, purcell: f64, coupling: f64, fss_ev: f64, background: f64, rate: f64, t: f64) -> Part {
    let tau = lifetime / purcell;
    let gamma = 1.0 / tau;
    // acoustic phonons blur the phase of the emitted light; 1 meV activation, fitted to 90 % overlap at 4 K for 200 ps
    let phonon = 1.0 / ((1e-3 * E / (KB * t.max(0.05))).exp() - 1.0);
    let dephase = 2e8 + 3e9 * phonon;
    let overlap = gamma / (gamma + 2.0 * dephase);
    // carriers escape from the dot when warm, 93 K is the highest published operating temperature for this type
    let bright = 1.0 / (1.0 + 2000.0 * (-0.08 * E / (KB * t.max(1.0))).exp());
    let signal = 1.0 - background;
    let g2 = 1.0 - signal * signal;
    let x = fss_ev * E * tau / HBAR;
    // Hudson et al. 2007 without cross-dephasing
    let fidelity = 0.25 * (1.0 + signal + 2.0 * signal / (1.0 + x * x));
    let eff = coupling * bright * (1.0 - (-1.0 / (rate * tau)).exp());
    let mut notes = vec![];
    if t > 93.0 { notes.push("Above 93 K, the highest temperature published for an entangled-light diode of this type, the output is very weak.".into()); }
    if fidelity < 0.5 { notes.push("The pairs are not entangled: reduce the fine structure splitting or shorten the lifetime with a cavity.".into()); }
    Part { values: vec![v("Photon energy", H * C / wavelength / E, "eV"), v("Emission time", tau, "s"), v("g2(0), 0 is a perfect single photon", g2, ""), v("Photon overlap (indistinguishability)", overlap, ""), v("Entanglement fidelity of pairs", fidelity, ""), v("Photons per pulse in the guide", eff, ""), v("Photon rate", eff * rate, "1/s")], notes, efficiency: eff, power_w: 1e-6 }
}
/// Spontaneous four-wave mixing in a ring; gamma = 1 /W/m is typical for silicon nitride.
pub fn pair_source(radius: f64, loss_db_m: f64, pump: f64, wavelength: f64) -> Part {
    let (ng, gamma) = (2.1, 1.0);
    let l = 2.0 * PI * radius;
    let a = loss_db_m / 4.342_944_8;
    let w = 2.0 * PI * C / wavelength;
    let qi = w * ng / (C * a);
    let q = qi / 2.0;
    let vg = C / ng;
    // Azzini et al. 2012
    let rate = (gamma * l).powi(2) * (q * vg / (PI * w * radius)).powi(3) * vg / (4.0 * PI * radius) * pump * pump;
    let width = w / (2.0 * PI) / q;
    let mu = rate / width;
    let mut notes = vec![];
    if mu > 0.1 { notes.push(format!("{mu:.2} pairs per coherence time: two pairs often arrive together. Lower the pump power.")); }
    Part { values: vec![v("Loaded quality factor", q, ""), v("Line width", width, "Hz"), v("Line spacing", vg / l, "Hz"), v("Pair rate", rate, "1/s"), v("Pairs per coherence time", mu, ""), v("Heralded g2(0)", 4.0 * mu / (1.0 + mu), "")], notes, efficiency: 0.5, power_w: pump * 0.1 }
}
pub fn interferometer(arm: f64, loss_db_m: f64, split_error: f64, p_pi: f64, phase: f64, electro_optic: bool, t: f64) -> Part {
    let len = arm + 280e-6;
    let trans = 10f64.powf(-(loss_db_m * len + 0.04) / 10.0);
    // each coupler has power splitting 1/2 + e; the worst leftover light in a nominally dark port
    let leak = (2.0 * split_error).powi(2);
    // the thermo-optic effect fades with the heat capacity of the glass
    let thermo = if t >= 100.0 { (t / 300.0).min(1.2) } else { (t / 300.0).powi(2).max(1e-5) };
    // an electric field holds the phase without current
    let power = if electro_optic { 0.0 } else { p_pi * phase / PI / thermo };
    let mut notes = vec![];
    if electro_optic { notes.push("Electro-optic shifters need a film such as barium titanate or lithium niobate. The demonstration process has none, so agree on it with the foundry.".into()); }
    else if t < 60.0 { notes.push(format!("Heaters barely shift the phase at {t} K: this setting would need {:.1} W. Switch the shifter to electro-optic.", power)); }
    Part { values: vec![v("Transmission", trans, ""), v("Light left in the dark port", leak, ""), v("Gate error for one photon", leak / 3.0 + 1e-5, ""), v("Split at output 1", 0.5 * (1.0 + phase.cos()), ""), v("Heater power", power, "W")], notes, efficiency: trans, power_w: power }
}
pub fn detector(len: f64, width: f64, tc: f64, bias: f64, absorption_db_m: f64, t: f64) -> Part {
    let absorb = 1.0 - 10f64.powf(-absorption_db_m * len / 10.0);
    let r = t / tc;
    let mut notes = vec![];
    if r >= 0.9 {
        notes.push(format!("At {t} K the wire (Tc {tc} K) is not usably superconducting, so it cannot detect anything."));
        return Part { values: vec![v("Absorbed light", absorb, ""), v("Efficiency", 0.0, "")], notes, efficiency: 0.0, power_w: 0.0 };
    }
    // switching current, internal efficiency plateau and dark counts against bias
    let isw = (1.0 - r * r).powf(1.5);
    let internal = 0.5 * (1.0 + ((bias * isw - 0.55 - 0.2 * (width / 80e-9 - 1.0)) / 0.08).tanh());
    let eff = absorb * internal;
    let dark = 1e-3 * ((bias - 0.8) * 60.0).exp() * (r * 6.0).exp();
    let squares = 2.0 * len / width;
    let dead = 3.0 * squares * 90e-12 / 50.0;
    if internal < 0.8 { notes.push("The wire is too wide, too warm or biased too low to react to every photon.".into()); }
    Part { values: vec![v("Efficiency", eff, ""), v("Absorbed light", absorb, ""), v("Internal efficiency", internal, ""), v("Dark counts", dark, "1/s"), v("Recovery time", dead, "s"), v("Highest count rate", 1.0 / dead, "1/s"), v("Timing jitter", 20e-12 + 0.02 * dead, "s")], notes, efficiency: eff, power_w: 1e-9 }
}
pub fn transducer(c_em: f64, c_om: f64, extraction: f64, f_mech: f64, t: f64) -> Part {
    let eff = extraction * extraction * 4.0 * c_em * c_om / (1.0 + c_em + c_om).powi(2);
    // light absorbed in the beam warms it by about 0.1 K per unit of optomechanical cooperativity
    let hot = (t * t + (0.1 * c_om).powi(2)).sqrt();
    let noise = bose(f_mech, hot) / (c_em.max(1e-9)) + 0.05 * c_om;
    let mut notes = vec![];
    if noise > eff.max(1e-12) { notes.push("The converter adds more noise than signal, so it cannot carry a quantum state directly. Heralding single photons can still work.".into()); }
    Part { values: vec![v("Conversion efficiency", eff, ""), v("Added noise", noise, "photons"), v("Mechanical temperature", hot, "K")], notes, efficiency: eff, power_w: 1e-6 * c_om }
}

// ── control electronics ─────────────────────────────────────────────────────
/// Switching power C V^2 f and leakage that freezes out below about 100 K.
pub fn processor(cores: f64, clock: f64, supply: f64, cap: f64, leak300: f64, t: f64) -> Part {
    let dynamic = cores * cap * supply * supply * clock;
    let leak = cores * leak300 * (-(300.0 - t.min(300.0)) / 40.0).exp();
    // thresholds rise when cold; about 0.1 V more is needed for the same speed
    let top = 1.4e9 * ((supply - if t < 50.0 { 0.35 } else { 0.25 }).max(0.0) / 0.45).powf(1.3);
    let mut notes = vec![];
    if clock > top { notes.push(format!("At {supply} V this logic reaches about {:.0} MHz, below the {:.0} MHz asked for.", top / 1e6, clock / 1e6)); }
    Part { values: vec![v("Power", dynamic + leak, "W"), v("Energy per cycle", cap * supply * supply, "J"), v("Leakage", leak, "W"), v("Highest clock at this voltage", top, "Hz"), v("Reaction time (20 cycles)", 20.0 / clock, "s")], notes, efficiency: 1.0, power_w: dynamic + leak }
}
/// Gate error a pulse generator adds: amplitude steps, clock jitter at the carrier.
pub fn driver(bits: f64, rate: f64, power: f64, jitter: f64, carrier: f64, outputs: f64) -> Part {
    let snr = 1.5 * 4f64.powf(bits);
    let amp = 1.0 / snr;
    let phase = (2.0 * PI * carrier * jitter).powi(2);
    // error of a pi pulse: (pi/2)^2/... relative amplitude and phase variance, averaged over input states
    let err = PI * PI / 6.0 * amp / 4.0 + phase / 3.0;
    let mut notes = vec![];
    if rate < 0.5e9 { notes.push("Below 0.5 GS/s the pulse edges of 20 to 30 ns gates are poorly shaped.".into()); }
    Part { values: vec![v("Gate error added", err, ""), v("Signal to noise", 10.0 * snr.log10(), "dB"), v("Power", power * outputs, "W")], notes, efficiency: 1.0, power_w: power * outputs }
}
pub fn digitizer(bits: f64, rate: f64, noise_k: f64, power: f64, f: f64) -> Part {
    // quantum efficiency of the chain: half a photon of vacuum against amplifier and rounding noise
    let added = KB * noise_k / (H * f) + 1.0 / (1.5 * 4f64.powf(bits));
    let eta = 0.5 / (0.5 + added);
    let mut notes = vec![];
    if eta < 0.05 { notes.push("Without a quantum-limited amplifier in front, readout needs long integration.".into()); }
    Part { values: vec![v("Measurement efficiency", eta, ""), v("Added noise", added, "photons"), v("Data rate", bits * rate, "bit/s"), v("Power", power, "W")], notes, efficiency: eta, power_w: power }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fluxonium_levels() {
        // EL small and EJ = 0: a plain oscillator
        let (e, ..) = fluxonium(0.0, 1e9, 1e9, 0.0);
        assert!((e[1] / 8e18f64.sqrt() - 1.0).abs() < 1e-9 && (e[2] / e[1] - 2.0).abs() < 1e-9);
        // published device: EJ 4.75, EC 1.25, EL 1.5 GHz has f01 = 0.58 GHz at half flux (values from scqubits)
        let (e, phi, n) = fluxonium(4.75e9, 1.25e9, 1.5e9, 0.5);
        assert!(e[1] > 0.3e9 && e[1] < 1.2e9, "{e:?}");
        assert!(phi > 1.0 && n < 0.3, "{phi} {n}");
        // the spectrum is symmetric about half a flux quantum
        let (a, b) = (fluxonium(4e9, 1e9, 1e9, 0.45).0[1], fluxonium(4e9, 1e9, 1e9, 0.55).0[1]);
        assert!((a / b - 1.0).abs() < 1e-6 && a > e[1] * 0.1);
    }
    #[test]
    fn ion_height_is_the_geometric_mean_of_the_rail_edges() {
        let s = Trap { rail: (50e-6, 98e-6), height: 70e-6, mass: 171.0, v: 150.0, f_rf: 45e6, f_qubit: 12.6e9, gate: 70e-6, t: 10.0 };
        let f = trap_field(&s);
        assert!((f.height_m - 70e-6).abs() < 1e-9, "{f:?}");
        assert!(f.mathieu_q < 0.9 && f.radial_hz > 0.5e6 && f.radial_hz < 20e6 && f.depth_ev > 0.005, "{f:?}");
        // secular frequency goes with V / (m f)
        let g = trap_field(&Trap { v: 300.0, ..s });
        assert!((g.radial_hz / f.radial_hz - 2.0).abs() < 1e-3);
    }
    #[test]
    fn colder_or_purer_is_better() {
        let s = |t, si29| spin_model(&Spin { b: 0.5, t, si29, pitch: 90e-9, gradient: 1.0, drive_v: 3e-3, exchange: 5e6, valley: 200e-6 });
        assert!(s(1.1, 800.0).t1_s < s(0.1, 800.0).t1_s && s(1.1, 800.0).t1_s < 4e-3 && s(1.1, 800.0).t1_s > 2e-3);
        assert!(s(0.1, 46700.0).t2_star_s < 1.1e-6 && s(0.1, 800.0).t2_star_s > 3e-6);
        assert!(nv_model(0.0, 300.0, 1.1, 0.1).t1_s > 3e-3 && nv_model(0.0, 300.0, 1.1, 0.1).t1_s < 9e-3, "about 6 ms at room temperature");
        assert!(nv_model(0.0, 4.0, 1.1, 0.1).readout_error < 0.05);
        let (hot, cold) = (cat_model(5e9, 2.0, 60e-6, 2e6, 0.02), cat_model(5e9, 8.0, 60e-6, 2e6, 0.02));
        assert!(cold.t1_s > 100.0 * hot.t1_s && cold.t2_s < hot.t2_s);
    }
    #[test]
    fn atoms_and_light() {
        // Aquila: 862.7 GHz um^6 and 2.5 MHz give a blockade radius near 8.4 um
        let a = atom_model(5e-6, 2.5e6, 862.7e9 * 1e-36, 10e-6, 300.0);
        assert!((a.values[0].value * 1e6 - 8.4).abs() < 0.2, "{}", a.values[0].value);
        assert!(a.gate2_error < 0.02);
        let e = |t| quantum_led(1.55e-6, 1e-9, 5.0, 0.7, 3e-6, 0.02, 100e6, t);
        assert!(e(4.0).values[3].value > e(40.0).values[3].value && e(4.0).values[4].value > 0.7);
        assert!(detector(60e-6, 80e-9, 10.0, 0.9, 4e5, 2.0).efficiency > 0.85 && detector(60e-6, 80e-9, 10.0, 0.9, 4e5, 9.5).efficiency == 0.0);
        assert!(interferometer(200e-6, 10.0, 0.01, 0.02, PI, false, 4.0).power_w > 1.0);
        assert_eq!(interferometer(200e-6, 10.0, 0.01, 0.02, PI, true, 4.0).power_w, 0.0);
        // matched large cooperativities convert everything the ports let through
        assert!((transducer(100.0, 100.0, 1.0, 5e9, 0.01).efficiency - 0.99).abs() < 0.01);
    }
}
