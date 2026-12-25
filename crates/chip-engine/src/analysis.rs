//! Predicted device behaviour from the drawn geometry. Every number is an estimate from the models in docs/PHYSICS.md.
use crate::devices::{self, Cooling, Device, Scale, TunableCoupler};
use chip_core::{Design, Kind, Pdk};
use chip_layout::{Layout, QubitGeo, Role};
use chip_physics::{cryo, line, pulse, qubit, system};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// Readout chain assumptions: overall measurement efficiency (half the signal leaves towards the input of a hanger
/// line), and integration time.
pub const READOUT_EFFICIENCY: f64 = 0.125;
pub const READOUT_TIME: f64 = 600e-9;
pub const GATE_TIME: f64 = 30e-9;
/// Residual frequency scatter after laser annealing of junctions (Hertzberg et al.), relative to 5 GHz.
pub const TUNED_SIGMA_HZ: f64 = 14e6;

#[derive(Debug, Clone, Serialize)]
pub struct Channel {
    pub name: &'static str,
    /// Limit this channel alone would set, seconds.
    pub limit_s: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Readout {
    pub resonator: String,
    pub f_hz: f64,
    pub detuning_hz: f64,
    pub g_hz: f64,
    /// Resonator shift between |0> and |1>.
    pub two_chi_hz: f64,
    pub kappa_hz: f64,
    pub qc: f64,
    pub qi: f64,
    pub n_crit: f64,
    pub n_used: f64,
    pub n_thermal: f64,
    pub error: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Qubit {
    pub id: String,
    pub tunable: bool,
    pub f01_hz: f64,
    pub alpha_hz: f64,
    pub ec_hz: f64,
    pub ej_hz: f64,
    pub ej_ec: f64,
    pub charge_dispersion_hz: f64,
    pub c_sigma_f: f64,
    pub ic_a: f64,
    pub lj_h: f64,
    pub rn_ohm: f64,
    pub jj_side_um: f64,
    pub junctions: usize,
    pub t1_s: f64,
    pub t2_s: f64,
    pub t1_channels: Vec<Channel>,
    pub dephasing_channels: Vec<Channel>,
    pub excited_population: f64,
    pub effective_temperature_k: f64,
    pub readout: Option<Readout>,
    pub gate_error: f64,
    pub gate_leakage: f64,
    /// Room-temperature drive line voltage at the chip for a 30 ns pi pulse, V peak.
    pub pi_pulse_v: Option<f64>,
    /// Flux line current for one flux quantum, A.
    pub flux_period_a: Option<f64>,
    pub mesh_change: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Coupling {
    pub wire: String,
    pub a: String,
    pub b: String,
    pub detuning_hz: f64,
    pub j_hz: f64,
    pub zz_hz: f64,
    pub bus_mode_hz: f64,
    pub length_um: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct CollisionOut {
    pub kind: u8,
    pub meaning: &'static str,
    pub qubits: Vec<String>,
    pub distance_hz: f64,
    pub bound_hz: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Feed {
    pub id: String,
    pub resonators: Vec<String>,
    pub f_hz: Vec<f64>,
    pub s21_db: Vec<f64>,
    #[serde(skip)]
    pub notches: Vec<system::Notch>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Advice {
    pub level: &'static str,
    pub topic: &'static str,
    pub object: String,
    pub text: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub stage_temperature_k: f64,
    pub cpw: line::Line,
    pub qubits: Vec<Qubit>,
    pub couplings: Vec<Coupling>,
    pub collisions: Vec<CollisionOut>,
    pub worst_margin_hz: f64,
    pub yield_as_made: Option<system::Yield>,
    pub yield_tuned: Option<system::Yield>,
    pub feeds: Vec<Feed>,
    pub cryostat: cryo::Budget,
    /// Components of other technologies, and couplers with an adjustable frequency.
    pub devices: Vec<Device>,
    pub couplers: Vec<TunableCoupler>,
    pub cooling: Cooling,
    pub scale: Option<Scale>,
    /// False when the metal or the junctions are not superconducting at the plate temperature.
    pub superconducting: bool,
    pub advice: Vec<Advice>,
}

fn erfc(x: f64) -> f64 {
    // Numerical Recipes rational Chebyshev fit, relative error below 1.2e-7
    let t = 1.0 / (1.0 + 0.5 * x.abs());
    let c = [-1.26551223, 1.00002368, 0.37409196, 0.09678418, -0.18628806, 0.27886807, -1.13520398, 1.48851587, -0.82215223, 0.17087277];
    let r = t * (-x * x + c.iter().rev().fold(0.0, |a, b| a * t + b)).exp();
    if x >= 0.0 { r } else { 2.0 - r }
}

fn meaning(k: u8) -> &'static str {
    match k {
        1 => "neighbours have the same f01",
        2 => "two-photon 0-2 transition of the control hits the target",
        3 => "f12 of the control equals f01 of the target",
        4 => "detuning is larger than the anharmonicity, so the cross-resonance gate is slow",
        5 => "two neighbours of a control share f01",
        6 => "f01 and f12 of two neighbours of a control coincide",
        _ => "control 0-2 transition equals the sum of two neighbours",
    }
}

fn analyse_qubit(q: &QubitGeo, d: &Design, pdk: &Pdk, l: &Layout) -> Qubit {
    let (s, cpw) = (&pdk.stack, &l.cpw);
    // the circuit models end at the transition; the caller reports a chip that is too warm
    let t = d.operating.stage_temperature_k.min(0.9 * s.jj_tc_k.min(s.metal_tc_k));
    let film = chip_layout::film(pdk);
    let sp = qubit::spectrum(q.ej_hz, q.ec_hz);
    let f = sp.f01;
    let tan = |gap: f64| s.surface_loss_10um * 10.0 / gap + s.substrate_tan_delta;
    // pairs broken by heat are in balance with the chip and excite the qubit too; the few left over at low temperature do not
    let hot = devices::thermal_qp(s.jj_tc_k, t);
    // (name, rate, photon number of the bath)
    let mut down: Vec<(&'static str, f64, f64)> = vec![
        ("Dielectric and surface loss", system::rate_dielectric(f, tan(q.gap_um), t), system::bose(f, t)),
        ("Quasiparticles", system::rate_quasiparticle(f, s.xqp + hot, chip_layout::jj_gap(pdk)), system::bose(f, t) * hot / (s.xqp + hot)),
    ];
    let line_n = cryo::line_photons(f, t);
    if let Some(c) = q.c_couple.get("drive") {
        down.push(("Drive line", system::rate_drive_line(*c, q.c_sigma, f, cpw.z0), line_n));
    }
    if q.flux_mutual_h > 0.0 {
        down.push(("Flux line", system::rate_flux_line(q.flux_mutual_h, q.ej_hz, q.ec_hz, q.asymmetry, f, 50.0), system::bose(f, t)));
    }
    let mut phi: Vec<Channel> = vec![];
    let mut push = |name, r: f64| phi.push(Channel { name, limit_s: 1.0 / r.max(1e-3) });
    // charge noise: slow offset-charge drift smears f01 by up to the dispersion
    push("Charge noise", PI * sp.charge_dispersion);
    if q.tunable {
        // at the sweet spot the slope vanishes; second order in the integrated 1/f amplitude (about 10 decades)
        let h = 1e-3;
        let f1 = qubit::f01(qubit::squid_ej(q.ej_hz, q.asymmetry, h), q.ec_hz);
        let curv = 2.0 * (f1 - f) / (h * h);
        push("Flux noise at the sweet spot", 2.0 * PI * curv.abs() * (s.flux_noise_uphi0 * 1e-6).powi(2) * 10.0);
    }
    let mut readout = None;
    if let Some(r) = l.resonators.iter().find(|r| r.qubit.as_ref().is_some_and(|p| p.c == q.id)) {
        let cc = q.c_couple.get(&r.qubit.as_ref().unwrap().p).copied().unwrap_or(0.0);
        let fr = line::quarter_wave_frequency(cpw, r.length_m, r.c_load);
        let g = system::g_capacitive(cc, q.c_sigma, line::quarter_wave_cap(cpw, r.length_m, r.c_load, fr), f, fr);
        let two_chi = qubit::two_chi(q.ej_hz, q.ec_hz, g, fr);
        let qc = if r.coupling_k > 0.0 { line::feedline_qc(r.coupling_k, r.coupler_m, fr, cpw.v) } else { f64::INFINITY };
        let qi = 1.0 / (tan(d.options.cpw_gap) * line::tls_tanh(fr, t) + 1.0 / line::conductor_q(cpw, film, fr, t));
        let kappa = fr / qc + fr / qi;
        down.push(("Decay through the resonator", system::rate_purcell(g, f, fr, kappa), line_n));
        let nth = cryo::line_photons(fr, t);
        push("Thermal photons in the resonator", system::rate_photon_dephasing(kappa, two_chi, nth));
        let nc = system::n_crit(g, f, fr);
        readout = Some(Readout { resonator: r.id.clone(), f_hz: fr, detuning_hz: fr - f, g_hz: g, two_chi_hz: two_chi, kappa_hz: kappa, qc, qi, n_crit: nc, n_used: (nc / 5.0).min(50.0), n_thermal: nth, error: 0.0 });
    }
    let rate: f64 = down.iter().map(|x| x.1).sum();
    let t1 = 1.0 / rate;
    let nth = down.iter().map(|x| x.1 * x.2).sum::<f64>() / rate;
    let t2 = 1.0 / (0.5 * rate + phi.iter().map(|c| 1.0 / c.limit_s).sum::<f64>());
    let p1 = nth / (1.0 + 2.0 * nth);
    if let Some(r) = &mut readout {
        // steered states differ by 2 sqrt(n) sin(phase); homodyne record of length READOUT_TIME
        let phase = (r.two_chi_hz.abs() / r.kappa_hz).atan();
        let sep2 = 4.0 * r.n_used * phase.sin().powi(2);
        let snr2 = READOUT_EFFICIENCY * 2.0 * PI * (r.f_hz / r.qc) * sep2 * READOUT_TIME;
        r.error = (0.5 * erfc((snr2 / 2.0).sqrt()) + 0.5 * READOUT_TIME / (2.0 * t1)).min(0.5);
    }
    let tr = pulse::evolve(sp.alpha, t1, t2, 0.0, nth, pulse::Pulse { duration: GATE_TIME, angle: PI, drag: 1.0, detuning: 0.0, square: false }, 4);
    let decay = (3.0 - (-GATE_TIME / t1).exp() - 2.0 * (-GATE_TIME / t2).exp()) / 6.0;
    let rn = qubit::rn(q.ic_a / q.junctions as f64, chip_layout::jj_gap(pdk));
    Qubit {
        id: q.id.clone(), tunable: q.tunable, f01_hz: f, alpha_hz: sp.alpha, ec_hz: q.ec_hz, ej_hz: q.ej_hz, ej_ec: q.ej_hz / q.ec_hz,
        charge_dispersion_hz: sp.charge_dispersion, c_sigma_f: q.c_sigma, ic_a: q.ic_a, lj_h: qubit::lj(q.ic_a), rn_ohm: rn, jj_side_um: q.jj_side_um, junctions: q.junctions,
        t1_s: t1, t2_s: t2, t1_channels: down.iter().map(|x| Channel { name: x.0, limit_s: 1.0 / x.1.max(1e-3) }).collect(), dephasing_channels: phi,
        excited_population: p1, effective_temperature_k: cryo::effective_temperature(f, nth.max(1e-300)),
        readout, gate_error: decay + tr.leakage, gate_leakage: tr.leakage,
        pi_pulse_v: q.c_couple.get("drive").map(|c| tr.peak_rabi * 2.0 * PI / qubit::drive_rate(*c, q.c_sigma, f, 1.0)),
        flux_period_a: (q.flux_mutual_h > 0.0).then(|| chip_core::consts::PHI0 / q.flux_mutual_h),
        mesh_change: q.mesh_change,
    }
}

/// Transmons and the fixed couplings between them, for the whole chip or only the named ones.
pub fn transmons(d: &Design, pdk: &Pdk, l: &Layout, only: Option<&[String]>) -> (Vec<Qubit>, Vec<Coupling>) {
    let geo: Vec<&QubitGeo> = l.qubits.iter().filter(|q| q.kind.is_qubit() && only.is_none_or(|o| o.contains(&q.id))).collect();
    let qubits: Vec<Qubit> = geo.par_iter().map(|q| analyse_qubit(q, d, pdk, l)).collect();
    let index: BTreeMap<&str, usize> = qubits.iter().enumerate().map(|(i, q)| (q.id.as_str(), i)).collect();
    let mut couplings: Vec<Coupling> = l.wires.par_iter().filter(|w| w.role == Role::Coupler).filter_map(|w| {
        let (i, j) = (*index.get(w.a.c.as_str())?, *index.get(w.b.c.as_str())?);
        let (qa, qb, ga, gb) = (&qubits[i], &qubits[j], geo[i], geo[j]);
        let len = w.length * 1e-6;
        // each pad loads the line with its capacitance to ground on top of the coupling itself
        let pad = |g: &QubitGeo, p: &str| (g.c_couple[p], g.c_load[p]);
        let ((c1, l1), (c2, l2)) = (pad(ga, &w.a.p), pad(gb, &w.b.p));
        let stretch = ((l1 - c1) + (l2 - c2)) / (l.cpw.c * len);
        let (z, v) = (l.cpw.z0 / (1.0 + stretch).sqrt(), l.cpw.v / (1.0 + stretch).sqrt());
        let jj = system::bus_j(c1, c2, z, v, len, ga.c_sigma, gb.c_sigma, qa.f01_hz, qb.f01_hz);
        Some(Coupling {
            wire: w.id.clone(), a: qa.id.clone(), b: qb.id.clone(), detuning_hz: qa.f01_hz - qb.f01_hz, j_hz: jj,
            zz_hz: system::zz(qa.f01_hz, qa.alpha_hz, qb.f01_hz, qb.alpha_hz, jj), bus_mode_hz: v / (2.0 * len), length_um: w.length,
        })
    }).collect();
    couplings.sort_by(|a, b| a.wire.len().cmp(&b.wire.len()).then(a.wire.cmp(&b.wire)));
    (qubits, couplings)
}

pub fn analyze(d: &Design, pdk: &Pdk, l: &Layout) -> Analysis {
    let (qubits, couplings) = transmons(d, pdk, l, None);
    let index: BTreeMap<&str, usize> = qubits.iter().enumerate().map(|(i, q)| (q.id.as_str(), i)).collect();
    let edges: Vec<(usize, usize)> = couplings.iter().map(|c| (index[c.a.as_str()], index[c.b.as_str()])).collect();
    let f: Vec<f64> = qubits.iter().map(|q| q.f01_hz).collect();
    let al: Vec<f64> = qubits.iter().map(|q| q.alpha_hz).collect();
    let mut collisions: Vec<CollisionOut> = system::collisions(&f, &al, &edges, 1.0).into_iter().map(|c| CollisionOut {
        kind: c.kind, meaning: meaning(c.kind), qubits: c.qubits.iter().map(|i| qubits[*i].id.clone()).collect(), distance_hz: c.distance, bound_hz: c.bound,
    }).collect();
    collisions.truncate(500);
    let samples = (2_000_000 / (f.len().max(1) * 20)).clamp(500, 10_000);
    let sigma = 0.5 * pdk.stack.sigma_rn;
    let run = |s: f64| (!edges.is_empty()).then(|| system::collision_yield(&f, &al, &edges, s, samples, 20260101));
    let worst = system::worst_margin(&f, &al, &edges);

    let mut feeds: Vec<Feed> = vec![];
    let line_of = readout_lines(d, l);
    let on_line = |r: &chip_layout::ResonatorGeo| r.feedline.as_ref().map(|f| &line_of[f]);
    let mut names: Vec<&String> = l.resonators.iter().filter_map(on_line).collect();
    names.sort();
    names.dedup();
    for id in names {
        let on: Vec<&str> = l.resonators.iter().filter(|r| on_line(r) == Some(id)).map(|r| r.id.as_str()).collect();
        let notches: Vec<system::Notch> = l.resonators.iter().filter(|r| on.contains(&r.id.as_str())).map(|r| {
            let f0 = line::quarter_wave_frequency(&l.cpw, r.length_m, r.c_load);
            let qc = line::feedline_qc(r.coupling_k, r.coupler_m, f0, l.cpw.v);
            let qi = qubits.iter().filter_map(|q| q.readout.as_ref()).find(|x| x.resonator == r.id).map_or(1e6, |x| x.qi);
            system::Notch { f0, qc, ql: 1.0 / (1.0 / qc + 1.0 / qi) }
        }).collect();
        let f_hz = sweep(&notches);
        let s21_db = f_hz.iter().map(|f| { let (a, b) = system::s21(&notches, *f); (20.0 * a.hypot(b).max(1e-6).log10() * 1e4).round() / 1e4 }).collect();
        feeds.push(Feed { id: id.clone(), resonators: on.iter().map(|s| s.to_string()).collect(), f_hz, s21_db, notches });
    }
    let count = |r: Role| l.wires.iter().filter(|w| w.role == r).count();
    let cryostat = cryo::budget(count(Role::Drive), count(Role::Flux), feeds.len());
    let t = d.operating.stage_temperature_k;
    let other = devices::all(d, pdk, l, t);
    // aluminium junctions matter only where there are some
    let tc = if l.junctions.is_empty() { pdk.stack.metal_tc_k } else { pdk.stack.metal_tc_k.min(pdk.stack.jj_tc_k) };
    let mut a = Analysis {
        cooling: devices::cooling(t, &other), devices: other, couplers: vec![], scale: None, superconducting: t < 0.95 * tc,
        stage_temperature_k: d.operating.stage_temperature_k, cpw: l.cpw.clone(), worst_margin_hz: if worst.is_finite() { worst } else { 0.0 },
        yield_as_made: run(sigma), yield_tuned: run(TUNED_SIGMA_HZ / 5e9), qubits, couplings, collisions, feeds, cryostat, advice: vec![],
    };
    a.couplers = devices::couplers(l, &a);
    a.scale = d.system.as_ref().and_then(|p| devices::scale(p, d, &a, crate::release::wafer_map(d, pdk).sites.len()));
    a.advice = advise(&a, d);
    a
}

/// Frequencies that resolve every notch without thousands of points in between.
fn sweep(n: &[system::Notch]) -> Vec<f64> {
    let (lo, hi) = n.iter().fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.f0), a.1.max(x.f0)));
    let mut f: Vec<f64> = (0..=200).map(|i| lo - 50e6 + (hi - lo + 100e6) * i as f64 / 200.0).collect();
    for x in n {
        let k = x.f0 / x.ql;
        f.extend((-40..=40).map(|i| x.f0 + k * 0.05 * i as f64 * (1.0 + (i as f64 / 10.0).powi(2))));
    }
    f.iter_mut().for_each(|x| *x = x.round());
    f.sort_by(f64::total_cmp);
    f.dedup();
    f
}

/// Feedline pieces joined end to end are one line for the signal. Maps each piece to the name of its line.
fn readout_lines(d: &Design, l: &Layout) -> BTreeMap<String, String> {
    let mut groups: Vec<(Vec<String>, Vec<&String>)> = vec![];
    for w in l.wires.iter().filter(|w| w.role == Role::Feedline) {
        let mut g = (vec![format!("{}.{}", w.a.c, w.a.p), format!("{}.{}", w.b.c, w.b.p)], vec![&w.id]);
        let (touch, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|x| x.0.iter().any(|p| g.0.contains(p)));
        for t in touch { g.0.extend(t.0); g.1.extend(t.1); }
        groups = rest;
        groups.push(g);
    }
    groups.iter().flat_map(|(_, ids)| {
        let name = ids.iter().filter(|i| d.component(i).is_some()).min().or(ids.iter().min()).unwrap();
        ids.iter().map(move |i| (i.to_string(), name.to_string()))
    }).collect()
}

fn advise(a: &Analysis, d: &Design) -> Vec<Advice> {
    let mut v = vec![];
    let mut say = |level, topic, object: &str, text: String| v.push(Advice { level, topic, object: object.into(), text });
    for q in &a.qubits {
        if q.ej_ec < 40.0 {
            say("warn", "Charge noise", &q.id, format!("EJ/EC is {:.0}. Below about 40 the frequency jumps with stray charge ({:.0} kHz here). Lengthen the arms or raise the frequency.", q.ej_ec, q.charge_dispersion_hz / 1e3));
        }
        if q.alpha_hz.abs() < 150e6 {
            say("warn", "Anharmonicity", &q.id, format!("Anharmonicity is only {:.0} MHz, so fast pulses leak into the third level. Make the shape smaller.", q.alpha_hz / 1e6));
        }
        if let Some(r) = &q.readout {
            if r.detuning_hz.abs() < 10.0 * r.g_hz {
                say("warn", "Readout", &q.id, format!("The resonator is only {:.1} g away. The dispersive model needs about 10 or more.", r.detuning_hz.abs() / r.g_hz));
            }
            let x = r.two_chi_hz.abs() / r.kappa_hz;
            if !(0.3..=3.0).contains(&x) {
                say("info", "Readout", &q.id, format!("2 chi / kappa is {x:.2}. Readout is fastest near 1: change the feedline coupler length or the readout pad."));
            }
        }
        let worst = q.t1_channels.iter().min_by(|a, b| a.limit_s.total_cmp(&b.limit_s)).unwrap();
        if worst.name != "Dielectric and surface loss" {
            say("warn", "Lifetime", &q.id, format!("{} limits T1 to {:.0} us, ahead of the materials.", worst.name, worst.limit_s * 1e6));
        }
    }
    for c in &a.couplings {
        if c.zz_hz.abs() > 200e3 {
            say("info", "Coupling", &c.wire, format!("Always-on ZZ between {} and {} is {:.0} kHz. Idle qubits pick up phase errors; reduce the coupler claws or change the detuning.", c.a, c.b, c.zz_hz / 1e3));
        }
        if c.bus_mode_hz < 1.3 * 5.5e9 && c.bus_mode_hz > 4e9 {
            say("warn", "Coupling", &c.wire, format!("The bus is long enough to resonate at {:.2} GHz, close to the qubits.", c.bus_mode_hz / 1e9));
        }
    }
    for f in &a.feeds {
        let mut n: Vec<&system::Notch> = f.notches.iter().collect();
        n.sort_by(|x, y| x.f0.total_cmp(&y.f0));
        for w in n.windows(2) {
            if w[1].f0 - w[0].f0 < 5.0 * (w[1].f0 / w[1].ql + w[0].f0 / w[0].ql) {
                say("warn", "Readout", &f.id, format!("Two resonators at {:.3} and {:.3} GHz overlap.", w[0].f0 / 1e9, w[1].f0 / 1e9));
            }
        }
        if n.len() > 10 {
            say("info", "Readout", &f.id, format!("{} resonators share this feedline. Eight to ten is common.", n.len()));
        }
    }
    if let Some(y) = a.yield_tuned.as_ref().filter(|y| y.fraction < 0.1 && a.qubits.iter().any(|q| !q.tunable)) {
        let al = a.qubits.iter().map(|q| q.alpha_hz).sum::<f64>() / a.qubits.len() as f64 / 1e6;
        say("warn", "Yield", "", format!("Even after laser tuning only {:.1} % of the chips would be free of frequency collisions. What helps: flux-tunable qubits, fewer couplings per qubit, fewer qubits, or more anharmonicity through shorter qubit arms (now {al:.0} MHz; published fixed-frequency lattices use about -330 MHz).", 100.0 * y.fraction));
    }
    if !a.collisions.is_empty() && a.qubits.iter().any(|q| !q.tunable) {
        say("warn", "Frequencies", "", format!("{} frequency collisions on the design targets. Use “Assign frequencies”.", a.collisions.len()));
    }
    let needs = d.components.iter().any(|c| c.kind.is_qubit() || matches!(c.kind, Kind::Coupler | Kind::Fluxonium | Kind::CatQubit | Kind::Tetron | Kind::Resonator | Kind::Snspd | Kind::Transducer));
    if !a.superconducting && needs {
        say("error", "Temperature", "", format!("At {} K the circuit is not superconducting, so its superconducting parts do not work. The numbers shown for them are those just below the transition.", d.operating.stage_temperature_k));
    }
    for x in &a.devices {
        for n in x.model.iter().flat_map(|m| &m.notes).chain(x.part.iter().flat_map(|p| &p.notes)) { say("info", x.kind.modality(), &x.id, n.clone()); }
    }
    for k in &a.couplers {
        if k.direct_hz == 0.0 {
            say("info", "Coupler", &k.id, format!("Smallest interaction is {:.2} MHz. A direct wire between {} and {} beside the coupler would let the two paths cancel, so that it can be switched off completely.", k.off_hz.abs() / 1e6, k.qubits[0], k.qubits[1]));
        }
    }
    if a.cooling.choice.is_none() {
        say("warn", "Cooling", "", format!("No standard refrigerator removes {:.3} mW at {} K. Move the controllers to a warmer stage or raise the temperature.", a.cooling.chip_heat_w * 1e3, d.operating.stage_temperature_k));
    }
    // the wiring budget describes a dilution refrigerator
    if d.operating.stage_temperature_k > 0.3 {
    } else if !a.cryostat.fits {
        say("warn", "Cryostat", "", "The wiring puts more heat into at least one stage than the reference refrigerator removes.".into());
    } else if a.cryostat.mixing_chamber_k > d.operating.stage_temperature_k {
        say("warn", "Cryostat", "", format!("With this wiring the coldest plate settles near {:.0} mK, above the {:.0} mK you set.", a.cryostat.mixing_chamber_k * 1e3, d.operating.stage_temperature_k * 1e3));
    }
    v
}

/// f01 and anharmonicity of a tunable qubit against flux.
#[derive(Debug, Clone, Serialize)]
pub struct Tuning {
    pub flux: Vec<f64>,
    pub f01_hz: Vec<f64>,
    pub t_phi_s: Vec<f64>,
}
pub fn tuning(q: &QubitGeo, pdk: &Pdk) -> Tuning {
    let f = |p: f64| qubit::f01(qubit::squid_ej(q.ej_hz, q.asymmetry, p), q.ec_hz);
    let flux: Vec<f64> = (0..=60).map(|i| -0.6 + 0.02 * i as f64).collect();
    let f01_hz: Vec<f64> = flux.par_iter().map(|p| f(*p)).collect();
    let t_phi_s = flux.par_iter().map(|p| {
        let slope = (f(p + 1e-4) - f(p - 1e-4)) / 2e-4;
        1.0 / system::rate_flux_dephasing(slope, pdk.stack.flux_noise_uphi0 * 1e-6).max(1e2)
    }).collect();
    Tuning { flux, f01_hz, t_phi_s }
}