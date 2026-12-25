//! Every bundled chip must build, pass all checks, have a finite analysis and survive a trip through a .sqc file.
use chip_core::sqc::Sqc;
use chip_core::Pdk;
use chip_engine::{analyze, catalogue, devices, emulator};
use rayon::prelude::*;

#[test]
fn every_chip_is_clean_and_complete() {
    let bad: Vec<String> = catalogue::ENTRIES.par_iter().flat_map(|e| {
        let mut out = vec![];
        let d = match e.design() { Ok(d) => d, Err(x) => return vec![format!("{}: {x}", e.id)] };
        let p = Pdk::bundled().into_iter().find(|p| p.id == d.process.id).unwrap();
        let l = match chip_layout::elaborate(&d, &p) { Ok(l) => l, Err(x) => return vec![format!("{}: {x}", e.id)] };
        let r = chip_verify::verify(&d, &p, &l);
        out.extend(r.issues.iter().filter(|i| i.severity == "error").take(6).map(|i| format!("{}: {} {} {:?}", e.id, i.rule, i.message, i.at)));
        let a = analyze(&d, &p, &l);
        out.extend(a.advice.iter().filter(|x| x.level == "error").map(|x| format!("{}: {}", e.id, x.text)));
        let text = serde_json::to_string(&a).unwrap();
        if text.contains("null,\"t2_s\"") || a.devices.iter().filter_map(|x| x.model.as_ref()).any(|m| ![m.f_hz, m.t1_s, m.t2_s, m.t2_star_s, m.gate1_error, m.gate2_error, m.readout_error].iter().all(|v| v.is_finite() && *v >= 0.0)) { out.push(format!("{}: a predicted value is not a number", e.id)); }
        // the count of the real device, where the design claims to have the same
        let n: usize = d.components.iter().map(devices::qubit_count).sum();
        if d.system.is_none() && !["photonic"].contains(&e.modality) && !["fluxonium-pair", "caltech-6100", "spin-resonator-link"].contains(&e.id) && n != e.qubits as usize { out.push(format!("{}: {n} qubits drawn, {} stated", e.id, e.qubits)); }
        if n >= 2 {
            let reg = emulator::Register::of(&a, &l);
            let job = emulator::Job { text: emulator::PROGRAMS[0].3.into(), shots: 200, seed: 1, on: Default::default(), qubits: vec![], frames: false };
            if let Err(x) = emulator::run(&reg, &job) { out.push(format!("{}: {x}", e.id)); }
        }
        let f = e.wrap(d.clone());
        let g = Sqc::from_text(&f.to_text()).unwrap();
        if g.design.digest() != d.digest() { out.push(format!("{}: changed by the file", e.id)); }
        if e.id == "hundred-thousand" {
            let s = a.scale.unwrap();
            // 0.1 x 0.1^((d+1)/2) reaches 1e-10 at distance 17, 577 qubits for each logical one
            let got = (s.qubits_per_chip, s.chips, s.code_distance, s.qubits_per_logical, s.logical_qubits);
            if got != (120, 834, Some(17), Some(577), Some(173)) || s.controller_power_w < 300.0 || s.refrigerators < 100 { out.push(format!("{}: {got:?} {} W, {} refrigerators", e.id, s.controller_power_w, s.refrigerators)); }
        }
        out
    }).collect();
    assert!(bad.is_empty(), "{} problems\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn published_couplings_are_met() {
    let edges = |id: &str| { let d = catalogue::find(id).unwrap().design().unwrap(); d.wires.iter().filter(|w| w.id.starts_with("wc")).count() };
    assert_eq!((edges("ibm-falcon-27"), edges("ibm-eagle-127"), edges("ibm-heron-156"), edges("ibm-nighthawk-120")), (28, 144, 176, 218));
    let ids: std::collections::BTreeSet<_> = catalogue::ENTRIES.iter().map(|e| e.id).collect();
    assert_eq!(ids.len(), catalogue::ENTRIES.len());
    for e in catalogue::ENTRIES { assert!(!e.published.is_empty() && e.published.iter().all(|f| f.2.starts_with("https://")), "{}", e.id); }
}
