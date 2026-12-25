//! Dilution refrigerator budget and thermal photons. Stage data, per-line loads and the noise recursion are from
//! Krinner et al., EPJ Quantum Technology 6, 2 (2019), Tables 1 and 2 and eq. 3 (Bluefors XLD400).
use crate::system::bose;
use serde::Serialize;

pub struct Stage {
    pub name: &'static str,
    pub temperature: f64,
    pub cooling_w: f64,
    /// Passive load per line (W): drive, flux, output.
    pub drive: f64,
    pub flux: f64,
    pub output: f64,
}
/// Output-line loads above the cold plate were not published; the drive value is used there as an upper estimate.
pub const STAGES: [Stage; 5] = [
    Stage { name: "50 K", temperature: 35.0, cooling_w: 30.0, drive: 45e-3, flux: 56e-3, output: 45e-3 },
    Stage { name: "4 K", temperature: 2.85, cooling_w: 1.5, drive: 1.0e-3, flux: 1.2e-3, output: 1.0e-3 },
    Stage { name: "Still", temperature: 0.882, cooling_w: 40e-3, drive: 4e-6, flux: 2e-6, output: 4e-6 },
    Stage { name: "Cold plate", temperature: 0.082, cooling_w: 200e-6, drive: 0.4e-6, flux: 0.29e-6, output: 0.29e-6 },
    Stage { name: "Mixing chamber", temperature: 0.006, cooling_w: 19e-6, drive: 0.013e-6, flux: 0.025e-6, output: 0.020e-6 },
];
/// Attenuators on drive and readout-input lines, dB per stage.
pub const ATTENUATION: [f64; 5] = [0.0, 20.0, 0.0, 20.0, 20.0];
/// Average drive power per line at the chip (design value in the paper: -78 dBm) at 33 % duty.
pub const DRIVE_DBM: f64 = -78.0;
/// Assumed dissipation of one cryogenic amplifier at 4 K.
pub const HEMT_W: f64 = 10e-3;
/// Average flux bias current and the effective resistances measured in the paper.
pub const FLUX_I_RMS: f64 = 0.577e-3;

#[derive(Debug, Clone, Serialize)]
pub struct StageLoad {
    pub name: String,
    pub temperature: f64,
    pub cooling_w: f64,
    pub passive_w: f64,
    pub active_w: f64,
    pub used: f64,
}
#[derive(Debug, Clone, Serialize)]
pub struct Budget {
    pub drive_lines: usize,
    pub flux_lines: usize,
    pub readout_pairs: usize,
    pub stages: Vec<StageLoad>,
    /// Plate temperature reached under load, from P = c (T^2 - T_base^2) through the 20 mK specification.
    pub mixing_chamber_k: f64,
    pub fits: bool,
}

pub fn budget(drive: usize, flux: usize, readout: usize) -> Budget {
    let (d, f, r) = (drive as f64, flux as f64, readout as f64);
    // power leaving each attenuator, walking up from the chip
    let mut out = 1e-3 * 10f64.powf(DRIVE_DBM / 10.0);
    let mut drive_active = [0.0; 5];
    for i in (0..5).rev() {
        let a = 10f64.powf(ATTENUATION[i] / 10.0);
        drive_active[i] = out * (a - 1.0);
        out *= a;
    }
    let i2 = FLUX_I_RMS * FLUX_I_RMS;
    let stages: Vec<StageLoad> = STAGES.iter().enumerate().map(|(i, s)| {
        let passive = (d + r) * s.drive + f * s.flux + r * s.output;
        let flux_active = match i { 3 => 0.42 * i2, 4 => 0.15 * i2, _ => 0.0 };
        let active = (d + r) * drive_active[i] + f * flux_active + if i == 1 { r * HEMT_W } else { 0.0 };
        StageLoad { name: s.name.into(), temperature: s.temperature, cooling_w: s.cooling_w, passive_w: passive, active_w: active, used: (passive + active) / s.cooling_w }
    }).collect();
    let base = STAGES[4].temperature;
    let c = STAGES[4].cooling_w / (0.02f64.powi(2) - base * base);
    let t = (base * base + (stages[4].passive_w + stages[4].active_w) / c).sqrt();
    let fits = stages.iter().all(|s| s.used < 1.0);
    Budget { drive_lines: drive, flux_lines: flux, readout_pairs: readout, stages, mixing_chamber_k: t, fits }
}

/// Photon occupation at the end of an attenuated input line, for a given mixing chamber temperature.
pub fn line_photons(f: f64, mxc_k: f64) -> f64 {
    let mut n = bose(f, 300.0);
    for (i, s) in STAGES.iter().enumerate() {
        let a = 10f64.powf(ATTENUATION[i] / 10.0);
        let t = if i == 4 { mxc_k } else { s.temperature };
        n = n / a + (a - 1.0) / a * bose(f, t);
    }
    n
}
/// Temperature at which a mode of frequency f would hold n photons.
pub fn effective_temperature(f: f64, n: f64) -> f64 {
    crate::H * f / (crate::KB * (1.0 / n + 1.0).ln())
}

// ── ways to cool ────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize)]
pub struct Method {
    pub id: &'static str,
    pub name: &'static str,
    pub how: &'static str,
    pub base_k: f64,
    /// Heat it removes at the asked temperature, W.
    pub power_w: f64,
    pub ok: bool,
    pub note: &'static str,
}
/// Cooling power of the dilution stage, from P = c (T^2 - T_base^2) through the 20 mK specification.
pub fn dilution_power(t: f64) -> f64 {
    let (s, b) = (&STAGES[4], STAGES[4].temperature);
    (s.cooling_w / (0.02f64.powi(2) - b * b) * (t * t - b * b)).max(0.0)
}
/// Every common method, simplest first, judged at temperature `t` with `heat` watts made on the chip. The powers of
/// the methods other than the dilution refrigerator are typical catalogue values, scaled linearly above the base.
pub fn options(t: f64, heat: f64) -> Vec<Method> {
    let linear = |base: f64, at: f64, p: f64| if t < base { 0.0 } else { p * ((t - base) / (at - base)).min(3.0) };
    let m = |id, name, how, base_k: f64, power_w: f64, note| Method { id, name, how, base_k, power_w, ok: t >= base_k && power_w >= heat.max(1e-9), note };
    let mut v = vec![
        m("room", "Room temperature", "Heat sink and air or water", 273.0, if t >= 273.0 { 100.0 } else { 0.0 }, "Enough for diamond spins, photon routing, and chips under vacuum with trapped atoms or ions."),
        m("nitrogen", "Liquid nitrogen", "Boiling nitrogen at 77 K", 77.0, linear(76.0, 80.0, 40.0), "One litre an hour removes about 45 W."),
        m("cooler", "Single-stage cryocooler", "Closed helium gas cycle, no liquid", 30.0, linear(25.0, 50.0, 30.0), "Often used for ion traps, whose surfaces heat the ions far less when cold."),
        m("pulse_tube", "4 K pulse tube", "Two-stage closed helium gas cycle", 2.8, linear(2.5, 4.2, 1.5), "For nanowire detectors, silicon photonics and control electronics."),
        m("one_k", "1 K pumped helium", "Helium-4 evaporates under a pump", 1.1, linear(1.0, 1.5, 0.1), "Hot silicon spin qubits aim for this stage because it removes far more heat than colder ones."),
        m("he3", "Helium-3 refrigerator", "The rare isotope evaporates at lower temperature", 0.28, linear(0.27, 0.35, 200e-6), "One charge lasts a day or two, then it has to be condensed again."),
        m("adr", "Magnetic refrigerator (ADR)", "A salt pill warms when magnetised and cools when the field is removed", 0.05, linear(0.045, 0.1, 1e-6), "No helium-3 needed. The simple kind works in shots of hours."),
        m("dilution", "Dilution refrigerator", "Helium-3 crosses into helium-4 and absorbs heat", 0.007, dilution_power(t), "The standard for superconducting, topological and most spin qubits. Runs without a break."),
    ];
    // nobody runs a colder machine than needed, but it would work
    v.iter_mut().filter(|x| x.id == "room" && t > 400.0).for_each(|x| x.ok = false);
    v
}
/// Heat capacity of copper, J/(kg K): Debye lattice (343 K) and conduction electrons.
pub fn copper_heat(t: f64) -> f64 {
    let x = 343.0 / t;
    let n = 200;
    let top = x.min(40.0);
    let h = top / n as f64;
    let s: f64 = (0..n).map(|i| { let y = (i as f64 + 0.5) * h; y.powi(4) * y.exp() / (y.exp() - 1.0).powi(2) * h }).sum();
    (9.0 * 8.314_46 * s / x.powi(3) + 0.695e-3 * t) / 0.063_546
}
#[derive(Debug, Clone, Serialize)]
pub struct Cooldown { pub time_s: Vec<f64>, pub temperature_k: Vec<f64>, pub reached: bool, pub end_k: f64 }
/// Cooling a copper plate of `mass` kg from 300 K with a pulse tube, and below 4 K with a dilution unit, against a steady heat load.
/// The pulse tube is taken as 0.36 W per kelvin up to 40 W.
pub fn cooldown(target: f64, mass: f64, heat: f64) -> Cooldown {
    let mut out = Cooldown { time_s: vec![0.0], temperature_k: vec![300.0], reached: target >= 300.0, end_k: 300.0 };
    let steps = 240;
    let k = (target / 300.0).powf(1.0 / steps as f64);
    let (mut t, mut s) = (300.0, 0.0);
    for _ in 0..steps {
        if target >= 300.0 { break; }
        let next = t * k;
        let mid = 0.5 * (t + next);
        let p = if mid > 4.0 { (0.36 * mid).min(40.0) } else { dilution_power(mid) } - heat;
        if p <= 0.0 { return out; }
        s += mass * copper_heat(mid) * (t - next) / p;
        t = next;
        out.time_s.push(s);
        out.temperature_k.push(t);
        out.end_k = t;
    }
    out.reached = true;
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn cooling_methods() {
        // copper: 385 J/(kg K) at room temperature, 0.09 at 4 K (NIST). The Debye model holds the volume constant, which
        // gives about 3 % less at room temperature than the measured value at constant pressure
        assert!((copper_heat(300.0) / 385.0 - 1.0).abs() < 0.05 && (copper_heat(4.0) / 0.091 - 1.0).abs() < 0.1, "{} {}", copper_heat(300.0), copper_heat(4.0));
        let first = |t, h| options(t, h).into_iter().find(|m| m.ok).map(|m| m.id);
        assert_eq!((first(0.015, 0.0), first(4.0, 0.1), first(1.2, 0.01), first(300.0, 1.0)), (Some("dilution"), Some("pulse_tube"), Some("one_k"), Some("room")));
        assert_eq!(first(0.015, 1e-3), None, "a milliwatt is too much for the coldest plate");
        let c = cooldown(0.02, 10.0, 0.0);
        assert!(c.reached && *c.time_s.last().unwrap() > 3600.0 && *c.time_s.last().unwrap() < 48.0 * 3600.0, "{:?}", c.time_s.last());
        let hot = cooldown(0.02, 10.0, 1e-3);
        assert!(!hot.reached && hot.end_k > 0.1 && hot.end_k < 0.2, "{}", hot.end_k);
    }
    use super::*;
    #[test]
    fn noise_photons_match_the_60_db_design_goal() {
        let n = line_photons(6e9, 0.015);
        assert!(n > 2e-4 && n < 6e-3, "about 1e-3 is the paper's target, got {n}");
        assert!((bose(6e9, effective_temperature(6e9, n)) / n - 1.0).abs() < 1e-9);
    }
    #[test]
    fn fifty_qubit_setup_fits() {
        // the paper runs 50 qubits: 50 drive, 50 flux, 8 readout pairs, and expects room for 150
        let b = budget(50, 50, 8);
        assert!(b.fits, "{b:?}");
        assert!(b.mixing_chamber_k < 0.025);
        assert!(!budget(3000, 3000, 400).fits);
        let zero = budget(0, 0, 0);
        assert!((zero.mixing_chamber_k - 0.006).abs() < 1e-12 && zero.stages.iter().all(|s| s.used == 0.0));
    }
}
