//! Predicted behaviour of every component that is not a transmon, tunable couplers, cooling, and the size of a whole machine.
use crate::analysis::Analysis;
use chip_core::{Component, Design, Kind, Pdk, SystemPlan};
use chip_layout::cells::param;
use chip_layout::{blocks, Layout, Role};
use chip_physics::modal::{self, Model, Part};
use chip_physics::{cryo, qubit, system};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Device {
    pub id: String,
    pub kind: Kind,
    pub modality: &'static str,
    /// Names of the qubits it holds.
    pub qubits: Vec<String>,
    /// Any pair of its qubits can interact directly.
    pub all_to_all: bool,
    pub model: Option<Model>,
    pub part: Option<Part>,
    /// Heat it puts on the plate, W.
    pub power_w: f64,
}

pub fn qubit_count(c: &Component) -> usize {
    let n = |k| param(c, k).round() as usize;
    match c.kind {
        Kind::Xmon | Kind::Pocket | Kind::Concentric | Kind::Fluxonium | Kind::CatQubit | Kind::Tetron => 1,
        Kind::SpinArray => n("dots"),
        Kind::Donor => n("donors"),
        Kind::IonTrap => n("zones") * n("ions"),
        Kind::AtomArray => n("columns") * n("rows"),
        Kind::ColorCenter => 1 + n("nuclei"),
        _ => 0,
    }
}
pub fn device(c: &Component, d: &Design, pdk: &Pdk, l: &Layout, t: f64) -> Option<Device> {
    let q = |k| param(c, k);
    let b = d.operating.magnetic_field_t;
    let used = |p: &str| d.wires.iter().any(|w| [&w.a, &w.b].iter().any(|x| x.c == c.id && x.p == p));
    let model: Option<Model> = match c.kind {
        Kind::Fluxonium => {
            let g = l.qubits.iter().find(|x| x.id == c.id)?;
            let s = &pdk.stack;
            let t = t.min(0.9 * s.jj_tc_k.min(s.metal_tc_k));
            let tan = s.surface_loss_10um * 10.0 / g.gap_um + s.substrate_tan_delta;
            Some(modal::fluxonium_model(g.ej_hz, g.ec_hz, g.el_hz, tan, s.flux_noise_uphi0 * 1e-6, s.xqp + thermal_qp(s.jj_tc_k, t), t))
        }
        Kind::CatQubit => Some(modal::cat_model(q("f_ghz") * 1e9, q("photons"), q("t1_us") * 1e-6, 2.0 * std::f64::consts::PI * q("kappa2_khz") * 1e3, t)),
        Kind::SpinArray => Some(modal::spin_model(&modal::Spin { b, t, si29: q("si29_ppm"), pitch: q("pitch_nm") * 1e-9, gradient: q("gradient_mt_nm"), drive_v: q("drive_mv") * 1e-3, exchange: q("exchange_mhz") * 1e6, valley: q("valley_uev") * 1e-6 })),
        Kind::Donor => Some(modal::donor_model(b, t, q("si29_ppm"), q("gate_us") * 1e-6)),
        Kind::Tetron => Some(modal::tetron_model(q("wire_um"), q("gap_uev") * 1e-6, q("xi_um"), q("dcq_ff") * 1e-15, t)),
        Kind::IonTrap => {
            let r = blocks::rf_rails(q("ion_height_um"));
            Some(modal::ion_model(&modal::Trap { rail: (r.0 * 1e-6, r.1 * 1e-6), height: q("ion_height_um") * 1e-6, mass: q("mass_u"), v: q("rf_v"), f_rf: q("rf_mhz") * 1e6, f_qubit: q("qubit_ghz") * 1e9, gate: q("gate_us") * 1e-6, t }).0)
        }
        Kind::AtomArray => Some(modal::atom_model(q("spacing_um") * 1e-6, q("rabi_mhz") * 1e6, q("c6_ghz_um6") * 1e9 * 1e-36, q("atom_uk") * 1e-6, t)),
        Kind::ColorCenter => Some(modal::nv_model(b, t, q("c13_pct"), q("collection"))),
        _ => None,
    };
    let part: Option<Part> = match c.kind {
        Kind::PhotonSource => Some(modal::quantum_led(q("wavelength_nm") * 1e-9, q("lifetime_ns") * 1e-9, q("purcell"), q("coupling"), q("splitting_uev") * 1e-6, q("background"), q("rate_mhz") * 1e6, t)),
        Kind::PairSource => Some(modal::pair_source(q("radius_um") * 1e-6, q("loss_db_m"), q("pump_mw") * 1e-3, q("wavelength_nm") * 1e-9)),
        Kind::Mzi => Some(modal::interferometer(q("arm_um") * 1e-6, q("loss_db_m"), q("split_error"), q("p_pi_mw") * 1e-3, q("phase_deg").to_radians(), q("electro_optic") >= 0.5, t)),
        Kind::Snspd => Some(modal::detector(q("length_um") * 1e-6, q("width_nm") * 1e-9, q("tc_k"), q("bias"), q("absorption_db_um") * 1e6, t)),
        Kind::Grating => { let e = 10f64.powf(-q("loss_db") / 10.0); Some(Part { values: vec![modal::Value { label: "Efficiency", value: e, unit: "" }], efficiency: e, ..Default::default() }) }
        Kind::Transducer => Some(modal::transducer(q("c_em"), q("c_om"), q("extraction"), q("mech_ghz") * 1e9, t)),
        Kind::ControlCpu => Some(modal::processor(q("cores"), q("clock_mhz") * 1e6, q("supply_v"), q("cap_pf") * 1e-12, q("leak_uw") * 1e-6, t)),
        Kind::PulseDriver => Some(modal::driver(q("bits"), q("rate_gsps") * 1e9, q("power_mw") * 1e-3, q("jitter_fs") * 1e-15, 5e9, ["p1", "p2", "p3", "p4"].iter().filter(|p| used(p)).count() as f64)),
        Kind::Digitizer => Some(modal::digitizer(q("bits"), q("rate_gsps") * 1e9, q("noise_k"), q("power_mw") * 1e-3, 7e9)),
        _ => None,
    };
    if model.is_none() && part.is_none() { return None; }
    let n = qubit_count(c);
    Some(Device {
        id: c.id.clone(), kind: c.kind, modality: c.kind.modality(), qubits: if n == 1 { vec![c.id.clone()] } else { (0..n).map(|i| format!("{}.{}", c.id, i + 1)).collect() },
        all_to_all: matches!(c.kind, Kind::IonTrap | Kind::AtomArray | Kind::Donor | Kind::ColorCenter), power_w: part.as_ref().map_or(0.0, |p| p.power_w), model, part,
    })
}
pub fn all(d: &Design, pdk: &Pdk, l: &Layout, t: f64) -> Vec<Device> {
    d.components.iter().filter_map(|c| device(c, d, pdk, l, t)).collect()
}
/// Share of Cooper pairs broken by heat.
pub fn thermal_qp(tc: f64, t: f64) -> f64 {
    let x = 1.764 * tc / t;
    if t >= tc { 1.0 } else { ((2.0 * std::f64::consts::PI / x).sqrt() * (-x).exp()).min(1.0) }
}

// ── tunable couplers ────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct TunableCoupler {
    pub id: String,
    pub qubits: [String; 2],
    pub f_max_hz: f64,
    pub f_min_hz: f64,
    pub g_hz: [f64; 2],
    /// Coupling that bypasses the coupler through a direct wire.
    pub direct_hz: f64,
    /// Smallest and largest usable interaction between the two qubits, and the flux for each.
    pub off_hz: f64,
    pub off_flux: f64,
    pub on_hz: f64,
    pub on_flux: f64,
    pub flux: Vec<f64>,
    pub j_hz: Vec<f64>,
}
/// Exchange through a coupler at frequency fc, counter-rotating terms included (Yan et al. 2018).
fn exchange(g: [f64; 2], f: [f64; 2], fc0: f64, fc: f64, direct: f64) -> f64 {
    let s = |i: usize| { let w = f[i]; 1.0 / (w - fc) - 1.0 / (w + fc) };
    // each g scales with the root of the coupler frequency
    let k = g[0] * g[1] * fc / fc0;
    direct + 0.5 * k * (s(0) + s(1))
}
pub fn couplers(l: &Layout, a: &Analysis) -> Vec<TunableCoupler> {
    l.qubits.iter().filter(|q| q.kind == Kind::Coupler).filter_map(|k| {
        let ends: Vec<_> = l.wires.iter().filter(|w| w.role == Role::Coupler).filter_map(|w| {
            let (own, far) = if w.a.c == k.id { (&w.a, &w.b) } else if w.b.c == k.id { (&w.b, &w.a) } else { return None };
            Some((w, own, far, a.qubits.iter().find(|q| q.id == far.c)?, l.qubits.iter().find(|q| q.id == far.c)?))
        }).collect();
        let [x, y] = &ends[..] else { return None };
        let f0 = qubit::f01(k.ej_hz, k.ec_hz);
        let g = [x, y].map(|(w, own, far, q, geo)| {
            let stretch = ((geo.c_load[&far.p] - geo.c_couple[&far.p]) + (k.c_load[&own.p] - k.c_couple[&own.p])) / (l.cpw.c * w.length * 1e-6);
            let (z, v) = (l.cpw.z0 / (1.0 + stretch).sqrt(), l.cpw.v / (1.0 + stretch).sqrt());
            system::bus_j(geo.c_couple[&far.p], k.c_couple[&own.p], z, v, w.length * 1e-6, geo.c_sigma, k.c_sigma, q.f01_hz, f0)
        });
        let ids = [x.3.id.clone(), y.3.id.clone()];
        let f = [x.3.f01_hz, y.3.f01_hz];
        let direct = a.couplings.iter().find(|c| (c.a == ids[0] && c.b == ids[1]) || (c.a == ids[1] && c.b == ids[0])).map_or(0.0, |c| c.j_hz.abs());
        let flux: Vec<f64> = (0..=100).map(|i| 0.005 * i as f64).collect();
        let fc: Vec<f64> = flux.iter().map(|p| qubit::f01(qubit::squid_ej(k.ej_hz, k.asymmetry, *p), k.ec_hz)).collect();
        // stay dispersive: the coupler must keep clear of both qubits
        let clear = |fc: f64| fc - f[0].max(f[1]) > 3.0 * g[0].abs().max(g[1].abs());
        let j: Vec<f64> = fc.iter().map(|c| exchange(g, f, f0, *c, direct)).collect();
        let ok: Vec<usize> = (0..flux.len()).filter(|i| clear(fc[*i])).collect();
        if ok.is_empty() { return None; }
        let off = *ok.iter().min_by(|p, q| j[**p].abs().total_cmp(&j[**q].abs())).unwrap();
        let on = *ok.iter().max_by(|p, q| j[**p].abs().total_cmp(&j[**q].abs())).unwrap();
        // a sign change between two samples means the coupling can be nulled exactly
        let null = ok.windows(2).any(|w| j[w[0]].signum() != j[w[1]].signum());
        let keep = ok.last().unwrap() + 1;
        Some(TunableCoupler { id: k.id.clone(), qubits: ids, f_max_hz: f0, f_min_hz: *fc.last().unwrap(), g_hz: g, direct_hz: direct, off_hz: if null { 0.0 } else { j[off] }, off_flux: flux[off], on_hz: j[on], on_flux: flux[on], flux: flux[..keep].to_vec(), j_hz: j[..keep].to_vec() })
    }).collect()
}

// ── cooling ─────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Cooling {
    pub temperature_k: f64,
    /// Heat made on the chip itself by controllers, heaters and lasers.
    pub chip_heat_w: f64,
    pub methods: Vec<cryo::Method>,
    pub choice: Option<&'static str>,
}
pub fn cooling(t: f64, devices: &[Device]) -> Cooling {
    let heat: f64 = devices.iter().map(|d| d.power_w).sum();
    let methods = cryo::options(t, heat);
    // the list starts with the simplest method
    let choice = methods.iter().find(|m| m.ok).map(|m| m.id);
    Cooling { temperature_k: t, chip_heat_w: heat, methods, choice }
}

// ── the whole machine ───────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Scale {
    pub physical_qubits: u64,
    pub qubits_per_chip: usize,
    pub chips: u64,
    pub wafers: Option<f64>,
    pub lines_per_qubit: f64,
    pub lines_to_room: u64,
    /// Heat per stage for the whole machine and the number of reference refrigerators that remove it.
    pub stages: Vec<cryo::StageLoad>,
    pub refrigerators: u64,
    pub controller_power_w: f64,
    pub code_distance: Option<u32>,
    pub qubits_per_logical: Option<u64>,
    pub logical_qubits: Option<u64>,
    pub logical_error: Option<f64>,
    pub syndrome_bits_per_s: f64,
    pub notes: Vec<String>,
}
/// Published power of cryogenic pulse controllers lies between 2 and 25 mW per qubit.
pub const CMOS_W_PER_QUBIT: f64 = 4e-3;
pub fn scale(p: &SystemPlan, d: &Design, a: &Analysis, dies: usize) -> Option<Scale> {
    let per: usize = d.components.iter().map(qubit_count).sum();
    if per == 0 { return None; }
    let n = p.physical_qubits as f64;
    let chips = p.physical_qubits.div_ceil(per as u64);
    let c = &a.cryostat;
    let (dr, fl, ro) = (c.drive_lines as f64 / per as f64, c.flux_lines as f64 / per as f64, c.readout_pairs as f64 / per as f64);
    let mut notes = vec![];
    // frequency multiplexing: 8 drives per line; cryogenic control: one data link per 100 qubits
    let (kd, kf, kr) = match p.wiring.as_str() { "direct" => (1.0, 1.0, 1.0), "multiplexed" => (1.0 / 8.0, 1.0 / 4.0, 1.0), _ => (0.0, 0.0, 0.0) };
    let cmos = p.wiring == "cryo_cmos";
    let (ld, lf, lr) = ((dr * kd * n).ceil() as usize, (fl * kf * n).ceil() as usize, (ro * kr * n).ceil() as usize);
    let link = if cmos { (n / 100.0).ceil() as usize } else { 0 };
    let mut stages = cryo::budget(ld + link, lf, lr).stages;
    let power = if cmos { n * CMOS_W_PER_QUBIT } else { 0.0 };
    if cmos { stages[1].active_w += power; stages[1].used = (stages[1].active_w + stages[1].passive_w) / stages[1].cooling_w; }
    let refrigerators = stages.iter().map(|s| s.used).fold(0.0, f64::max).ceil().max(1.0) as u64;
    // surface code: logical error per round 0.1 (p/pth)^((d+1)/2) with a 1 % threshold, 2 d^2 - 1 qubits
    let logical = |k: u32| 0.1 * (p.gate_error / 0.01).powf((k as f64 + 1.0) / 2.0);
    let dist = (p.gate_error < 0.01).then(|| (1..500).map(|k| 2 * k + 1).find(|k| logical(*k) <= p.logical_error * (1.0 + 1e-9))).flatten();
    if dist.is_none() { notes.push("With this gate error the surface code cannot reach the wanted logical error. It needs clearly less than 1 %.".into()); }
    let each = dist.map(|k| 2 * k as u64 * k as u64 - 1);
    if refrigerators > 1 { notes.push(format!("The heat needs {refrigerators} refrigerators of the reference size. Larger helium plants reduce the count, not the heat.")); }
    if chips > 1 { notes.push(format!("{chips} chips must be linked by couplers, microwave links or optical fibre. Links between chips are slower and noisier than wires on a chip and are not modelled here.")); }
    let good = a.yield_tuned.as_ref().map_or(1.0, |y| y.fraction);
    Some(Scale {
        physical_qubits: p.physical_qubits, qubits_per_chip: per, chips, wafers: (dies > 0 && good > 0.0).then(|| chips as f64 / (dies as f64 * good)), lines_per_qubit: dr + fl + 2.0 * ro,
        lines_to_room: (ld + lf + 2 * lr + link) as u64, stages, refrigerators, controller_power_w: power, code_distance: dist, qubits_per_logical: each,
        logical_qubits: each.map(|e| p.physical_qubits / e), logical_error: dist.map(logical), syndrome_bits_per_s: n / 2.0 / 1e-6, notes,
    })
}
