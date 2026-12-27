//! Parametric cells. Everything is in micrometres in the cell's own frame; +y is up.
use crate::geom::rect;
use chip_core::{bad, Component, Kind, Options, Purpose, Result};
use chip_physics::field::Rect;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize)]
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub help: &'static str,
}
const fn p(key: &'static str, label: &'static str, unit: &'static str, default: f64, min: f64, max: f64, help: &'static str) -> Param {
    Param { key, label, unit, default, min, max, help }
}
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub kind: Kind,
    pub name: &'static str,
    pub prefix: &'static str,
    pub summary: &'static str,
    pub pins: &'static [(&'static str, &'static str)],
    pub params: &'static [Param],
}

const F01: Param = p("f01_ghz", "Target f01", "GHz", 5.0, 2.0, 9.0, "Qubit frequency. The junction size is computed from this and the capacitance of the drawn shape.");
pub static LIBRARY: &[Entry] = &[
    Entry { kind: Kind::Xmon, name: "Xmon qubit", prefix: "Q", summary: "Grounded cross-shaped transmon with four coupler arms, readout, drive and optional flux line",
        pins: &[("n", "Coupler north"), ("e", "Coupler east"), ("s", "Coupler south"), ("w", "Coupler west"), ("ro", "Readout"), ("drive", "XY drive"), ("flux", "Flux line (tunable only)")],
        params: &[F01,
            p("tunable", "Flux tunable", "", 0.0, 0.0, 1.0, "Two junctions in a loop instead of one, so a flux line can lower the frequency."),
            p("asymmetry", "SQUID asymmetry", "", 0.1, 0.0, 0.9, "Relative difference of the two junctions. Only used when tunable."),
            p("arm_length", "Arm length", "um", 150.0, 60.0, 500.0, "From the centre to the end of each arm. Longer arms add capacitance and lower the anharmonicity."),
            p("arm_width", "Arm width", "um", 24.0, 6.0, 100.0, ""),
            p("arm_gap", "Arm gap", "um", 24.0, 6.0, 100.0, "Distance from the cross to ground. A wider gap lowers surface loss."),
            p("claw_length", "Coupler claw length", "um", 10.0, 0.0, 300.0, "How far each coupler reaches along its arm. Longer means stronger qubit-qubit coupling."),
            p("claw_spacing", "Coupler claw spacing", "um", 12.0, 3.0, 50.0, ""),
            p("readout_length", "Readout pad length", "um", 30.0, 15.0, 300.0, "Longer means stronger coupling to the readout resonator."),
            p("readout_spacing", "Readout pad spacing", "um", 16.0, 3.0, 50.0, ""),
            p("drive_distance", "Drive line distance", "um", 70.0, 5.0, 300.0, "Ground left between the cross and the drive line tip. Closer means faster gates and more decay into the line.")] },
    Entry { kind: Kind::Pocket, name: "Pocket transmon", prefix: "Q", summary: "Two floating pads in a pocket, fixed frequency",
        pins: &[("ro", "Readout"), ("nw", "Coupler north-west"), ("se", "Coupler south-east"), ("sw", "Coupler south-west"), ("drive", "XY drive")],
        params: &[F01,
            p("pad_width", "Pad width", "um", 400.0, 100.0, 1000.0, ""),
            p("pad_height", "Pad height", "um", 90.0, 20.0, 400.0, ""),
            p("pad_gap", "Gap between pads", "um", 30.0, 15.0, 200.0, ""),
            p("pocket_margin", "Pocket margin", "um", 80.0, 30.0, 400.0, "Distance from the pads to the pocket wall at the sides."),
            p("coupler_width", "Coupling pad width", "um", 100.0, 20.0, 400.0, "Wider means stronger coupling."),
            p("coupler_spacing", "Coupling pad spacing", "um", 15.0, 3.0, 100.0, ""),
            p("drive_distance", "Drive line distance", "um", 15.0, 5.0, 300.0, "")] },
    Entry { kind: Kind::Resonator, name: "Readout resonator", prefix: "R", summary: "Quarter-wave meander. Its length is solved for the target frequency, including the connecting wire and the qubit pad",
        pins: &[("q", "Qubit side")],
        params: &[
            p("f_ghz", "Target frequency", "GHz", 7.0, 3.0, 12.0, ""),
            p("coupler_length", "Feedline coupler length", "um", 420.0, 60.0, 1500.0, "Length that runs beside the feedline. Longer means a faster, broader resonator."),
            p("coupler_web", "Ground strip to feedline", "um", 5.0, 4.0, 100.0, "Ground metal left between the resonator and the feedline."),
            p("width", "Meander width", "um", 560.0, 200.0, 3000.0, ""),
            p("pitch", "Meander pitch", "um", 64.0, 40.0, 300.0, "")] },
    Entry { kind: Kind::Feedline, name: "Feedline", prefix: "F", summary: "Straight readout bus that resonators snap to",
        pins: &[("a", "End A"), ("b", "End B")],
        params: &[p("length", "Length", "um", 2000.0, 100.0, 100_000.0, "")] },
    Entry { kind: Kind::Launchpad, name: "Launch pad", prefix: "L", summary: "Wire-bond pad with an impedance-matched taper",
        pins: &[("c", "Line")],
        params: &[p("pad", "Pad size", "um", 160.0, 60.0, 500.0, ""), p("taper", "Taper length", "um", 160.0, 20.0, 1000.0, "")] },
    Entry { kind: Kind::Bump, name: "Bump pad", prefix: "B", summary: "Vertical connection for chips too large to wire from the edge",
        pins: &[("c", "Line")],
        params: &[p("pad", "Pad size", "um", 60.0, 30.0, 300.0, ""), p("gap", "Pad gap", "um", 30.0, 6.0, 200.0, "")] },
    Entry { kind: Kind::JjTest, name: "Junction test array", prefix: "T", summary: "Probe pads with junctions of stepped size, for room-temperature resistance",
        pins: &[],
        params: &[p("count", "Junctions", "", 5.0, 1.0, 20.0, ""), p("width_nm", "Nominal junction side", "nm", 170.0, 50.0, 2000.0, "The array steps from 80 % to 120 % of this."), p("pad", "Pad size", "um", 100.0, 40.0, 300.0, "")] },
    Entry { kind: Kind::Mark, name: "Alignment mark", prefix: "M", summary: "Cross for lithography registration",
        pins: &[],
        params: &[p("size", "Size", "um", 100.0, 20.0, 500.0, ""), p("line", "Line width", "um", 10.0, 2.0, 50.0, "")] },
    Entry { kind: Kind::Shape, name: "Own shape", prefix: "S", summary: "A shape from your own mask file. Its capacitances are computed from the drawing",
        pins: &[("p1", "Pin 1"), ("p2", "Pin 2"), ("p3", "Pin 3"), ("p4", "Pin 4"), ("p5", "Pin 5"), ("p6", "Pin 6"), ("p7", "Pin 7"), ("p8", "Pin 8")],
        params: &[] },
    // ── more superconducting circuits ──
    Entry { kind: Kind::Concentric, name: "Concentric transmon", prefix: "Q", summary: "Disc and ring joined by a junction, fixed frequency. The round shape keeps its field close",
        pins: &[("ro", "Readout"), ("e", "Coupler east"), ("s", "Coupler south"), ("w", "Coupler west"), ("drive", "XY drive")],
        params: &[F01,
            p("island_diameter", "Disc diameter", "um", 240.0, 80.0, 400.0, "Larger means more capacitance and less anharmonicity."),
            p("ring_gap", "Gap between disc and ring", "um", 30.0, 15.0, 100.0, "The junction bridges this gap. A wider gap lowers surface loss."),
            p("ring_width", "Ring width", "um", 50.0, 15.0, 200.0, ""),
            p("pocket_margin", "Pocket margin", "um", 70.0, 30.0, 400.0, "Distance from the ring to the ground plane."),
            p("coupler_angle", "Coupling pad angle", "deg", 40.0, 10.0, 75.0, "Part of the circle that each coupling pad follows. Wider means stronger coupling."),
            p("coupler_spacing", "Coupling pad spacing", "um", 15.0, 4.0, 100.0, ""),
            p("drive_distance", "Drive line distance", "um", 15.0, 5.0, 300.0, "")] },
    Entry { kind: Kind::Capacitor, name: "Finger capacitor", prefix: "J", summary: "Two interlocking combs: a capacitor in series with a line, for input couplers and filters",
        pins: &[("a", "Side A"), ("b", "Side B")],
        params: &[p("fingers", "Fingers", "", 6.0, 2.0, 40.0, "Both sides together."), p("finger_length", "Finger length", "um", 100.0, 10.0, 500.0, "Length over which neighbouring fingers face each other."),
            p("finger_width", "Finger width", "um", 4.0, 4.0, 50.0, ""), p("finger_gap", "Gap between fingers", "um", 4.0, 3.0, 50.0, ""), p("ground_gap", "Distance to ground", "um", 20.0, 6.0, 100.0, "")] },
    Entry { kind: Kind::Coupler, name: "Tunable coupler", prefix: "K", summary: "Flux-tunable transmon between two qubits. Its frequency sets how strongly they interact",
        pins: &[("n", "North arm"), ("e", "East arm"), ("s", "South arm"), ("w", "West arm"), ("flux", "Flux line")],
        params: &[p("f01_ghz", "Highest frequency", "GHz", 7.0, 3.0, 12.0, "Frequency at zero flux. It sits above the qubits and is lowered to switch the interaction on."),
            p("asymmetry", "SQUID asymmetry", "", 0.1, 0.0, 0.9, "Relative difference of the two junctions. Sets the lowest reachable frequency."),
            p("arm_length", "Arm length", "um", 150.0, 60.0, 500.0, ""), p("arm_width", "Arm width", "um", 24.0, 6.0, 100.0, ""), p("arm_gap", "Arm gap", "um", 24.0, 6.0, 100.0, ""),
            p("claw_length", "Coupler claw length", "um", 50.0, 0.0, 300.0, "Longer means stronger coupling to the qubits."), p("claw_spacing", "Coupler claw spacing", "um", 6.0, 3.0, 50.0, "")] },
    Entry { kind: Kind::Fluxonium, name: "Fluxonium qubit", prefix: "Q", summary: "Small junction shunted by a long junction array. Low frequency, large anharmonicity, long life",
        pins: &[("ro", "Readout"), ("nw", "Coupler north-west"), ("se", "Coupler south-east"), ("sw", "Coupler south-west"), ("drive", "Drive and flux")],
        params: &[p("ej_ghz", "EJ of the small junction", "GHz", 5.5, 1.0, 20.0, "Josephson energy divided by h."), p("el_ghz", "EL of the array", "GHz", 0.8, 0.1, 3.0, "Inductive energy divided by h. The array junction size follows from it."),
            p("array", "Junctions in the array", "", 100.0, 40.0, 200.0, ""),
            p("pad_width", "Pad width", "um", 220.0, 100.0, 1000.0, "Pad size sets the charging energy."), p("pad_height", "Pad height", "um", 60.0, 20.0, 400.0, ""), p("pad_gap", "Gap between pads", "um", 40.0, 25.0, 200.0, ""),
            p("pocket_margin", "Pocket margin", "um", 80.0, 30.0, 400.0, ""), p("coupler_width", "Coupling pad width", "um", 70.0, 20.0, 400.0, ""), p("coupler_spacing", "Coupling pad spacing", "um", 15.0, 3.0, 100.0, ""), p("drive_distance", "Drive line distance", "um", 15.0, 5.0, 300.0, "")] },
    Entry { kind: Kind::CatQubit, name: "Cat qubit", prefix: "C", summary: "Oscillator held in two opposite states by two-photon loss, which suppresses bit flips",
        pins: &[("ro", "Readout"), ("drive", "Pump and drive"), ("e", "Coupler east"), ("w", "Coupler west")],
        params: &[p("f_ghz", "Storage frequency", "GHz", 5.5, 3.0, 9.0, ""), p("photons", "Mean photons", "", 6.0, 1.0, 20.0, "Bit flips fall exponentially with this, phase flips rise in proportion."),
            p("t1_us", "Storage lifetime", "us", 60.0, 1.0, 2000.0, "Single-photon lifetime of the storage mode. Enter your measured value."), p("kappa2_khz", "Two-photon loss rate", "kHz", 300.0, 1.0, 5000.0, "Rate at which the engineered loss pulls the state back."),
            p("ats_ic_na", "Junction critical current", "nA", 100.0, 20.0, 2000.0, "Of each junction in the mixing element."), p("size_um", "Island width", "um", 300.0, 180.0, 1000.0, "")] },
    // ── semiconductor and topological ──
    Entry { kind: Kind::SpinArray, name: "Spin qubit array", prefix: "S", summary: "Row of gate-defined quantum dots in silicon, one electron spin each. Works in a magnetic field, up to about 1 K",
        pins: &[("ro", "Charge sensor"), ("drive", "Microwave drive"), ("e", "Link east"), ("w", "Link west")],
        params: &[p("dots", "Dots", "", 6.0, 1.0, 12.0, "Number of quantum dots, one qubit each."), p("pitch_nm", "Dot pitch", "nm", 90.0, 60.0, 200.0, "Distance between neighbouring plunger gates."),
            p("si29_ppm", "Residual silicon-29", "ppm", 800.0, 1.0, 46700.0, "Nuclear spins that disturb the qubits. Natural silicon has 46700 ppm."), p("gradient_mt_nm", "Magnet gradient", "mT/nm", 1.0, 0.0, 3.0, "Field gradient of the micromagnet, which lets an electric signal drive the spin. 0 leaves the magnet out."),
            p("drive_mv", "Drive amplitude", "mV", 3.0, 0.1, 20.0, ""), p("exchange_mhz", "Exchange when on", "MHz", 5.0, 0.1, 100.0, "Interaction between neighbours during a two-qubit gate."), p("valley_uev", "Valley splitting", "ueV", 200.0, 10.0, 1000.0, "Must stay well above the thermal energy for readout to work.")] },
    Entry { kind: Kind::Donor, name: "Donor spin qubits", prefix: "P", summary: "Implanted phosphorus nuclei that share an electron. Very long memory, atom-size qubits",
        pins: &[("ro", "Charge sensor"), ("drive", "Microwave drive")],
        params: &[p("donors", "Donors", "", 2.0, 1.0, 4.0, ""), p("pitch_nm", "Donor spacing", "nm", 25.0, 21.0, 100.0, ""), p("si29_ppm", "Residual silicon-29", "ppm", 730.0, 1.0, 46700.0, ""), p("gate_us", "Nuclear gate time", "us", 12.0, 1.0, 200.0, "")] },
    Entry { kind: Kind::Tetron, name: "Majorana tetron", prefix: "M", summary: "Two topological wires joined by a backbone. The research goal is a qubit protected by its shape; still unproven",
        pins: &[("ro", "Loop readout"), ("e", "Link east"), ("w", "Link west")],
        params: &[p("wire_um", "Topological segment", "um", 3.0, 1.0, 10.0, "Length of each segment. Longer protects better."), p("gap_uev", "Topological gap", "ueV", 25.0, 5.0, 200.0, "Published devices reach 20 to 60."), p("xi_um", "Coherence length", "um", 0.5, 0.05, 3.0, "How far the end states reach into the wire."),
            p("dcq_ff", "Capacitance signal", "fF", 1.0, 0.05, 5.0, "Quantum capacitance difference between the two parities.")] },
    // ── atoms and defects ──
    Entry { kind: Kind::IonTrap, name: "Surface ion trap", prefix: "I", summary: "Electrodes that hold a row of ions above the chip in vacuum and move them between zones",
        pins: &[("rf", "RF supply"), ("a", "Channel A"), ("b", "Channel B")],
        params: &[p("zones", "Zones", "", 4.0, 1.0, 64.0, "Each zone holds one ion crystal."), p("ions", "Qubits per zone", "", 2.0, 1.0, 4.0, ""), p("ion_height_um", "Ion height", "um", 70.0, 30.0, 200.0, "Set by the electrode widths. Lower traps harder but heats the ions much faster."),
            p("mass_u", "Ion mass", "u", 137.0, 9.0, 226.0, "Barium 137, ytterbium 171, calcium 40, beryllium 9."), p("qubit_ghz", "Qubit frequency", "GHz", 8.038, 0.1, 50.0, "Hyperfine splitting: barium-137 8.038, ytterbium-171 12.643."),
            p("rf_v", "RF amplitude", "V", 150.0, 5.0, 1000.0, ""), p("rf_mhz", "RF frequency", "MHz", 45.0, 5.0, 200.0, ""), p("gate_us", "Two-qubit gate time", "us", 70.0, 1.0, 1000.0, ""), p("slot", "Slot for laser light", "", 0.0, 0.0, 1.0, "Etched opening under the ions instead of a centre electrode.")] },
    Entry { kind: Kind::AtomArray, name: "Neutral atom array", prefix: "A", summary: "Window and trap pattern for atoms held in optical tweezers. Atoms interact when excited to Rydberg states",
        pins: &[],
        params: &[p("columns", "Columns", "", 8.0, 1.0, 80.0, ""), p("rows", "Rows", "", 8.0, 1.0, 80.0, ""), p("spacing_um", "Atom spacing", "um", 5.0, 2.0, 20.0, "Below the blockade radius neighbours interact strongly."),
            p("rabi_mhz", "Rydberg Rabi frequency", "MHz", 2.5, 0.1, 20.0, ""), p("atom_uk", "Atom temperature", "uK", 10.0, 0.1, 200.0, ""), p("c6_ghz_um6", "C6 / h", "GHz um^6", 862.7, 1.0, 100000.0, "Interaction strength. 862.7 is rubidium in the 70S state.")] },
    Entry { kind: Kind::ColorCenter, name: "Diamond NV centre", prefix: "N", summary: "Electron spin of a defect in diamond with nearby carbon nuclei as memory. Works even at room temperature",
        pins: &[("drive", "Microwave drive"), ("opt", "Light")],
        params: &[p("nuclei", "Nuclear memory spins", "", 4.0, 0.0, 10.0, ""), p("c13_pct", "Carbon-13", "%", 1.1, 0.001, 1.1, "Natural diamond has 1.1 %."), p("collection", "Light collected", "", 0.1, 0.0001, 0.9, "Share of the emitted light that reaches the guide.")] },
    // ── light ──
    Entry { kind: Kind::PhotonSource, name: "Quantum LED", prefix: "E", summary: "Quantum dot in a diode: a voltage makes it emit single or entangled photons into a waveguide",
        pins: &[("bias", "Bias voltage"), ("opt", "Light out")],
        params: &[p("wavelength_nm", "Wavelength", "nm", 1550.0, 600.0, 1700.0, ""), p("lifetime_ns", "Emitter lifetime", "ns", 1.0, 0.1, 10.0, "Without a cavity."), p("purcell", "Purcell factor", "", 5.0, 1.0, 50.0, "How much the cavity speeds up the emission."),
            p("coupling", "Light into the guide", "", 0.7, 0.01, 0.99, ""), p("splitting_uev", "Fine structure splitting", "ueV", 3.0, 0.0, 50.0, "Must be small for entangled pairs."), p("background", "Background light", "", 0.02, 0.0, 0.5, "Share of the light that does not come from the dot."), p("rate_mhz", "Pulse rate", "MHz", 100.0, 0.1, 2000.0, "")] },
    Entry { kind: Kind::PairSource, name: "Photon pair source", prefix: "O", summary: "Ring resonator that turns two laser photons into a pair of single photons",
        pins: &[("in", "Pump in"), ("opt", "Light out")],
        params: &[p("radius_um", "Ring radius", "um", 60.0, 20.0, 500.0, ""), p("loss_db_m", "Guide loss", "dB/m", 10.0, 0.1, 1000.0, "Sets how sharp the ring resonance is."), p("pump_mw", "Pump power", "mW", 1.0, 0.001, 100.0, ""), p("wavelength_nm", "Wavelength", "nm", 1550.0, 600.0, 1700.0, "")] },
    Entry { kind: Kind::Mzi, name: "Interferometer", prefix: "X", summary: "Two couplers and a phase shifter. A mesh of these performs any operation on light",
        pins: &[("in1", "Input 1"), ("in2", "Input 2"), ("out1", "Output 1"), ("out2", "Output 2")],
        params: &[p("arm_um", "Phase shifter length", "um", 200.0, 50.0, 2000.0, ""), p("phase_deg", "Phase setting", "deg", 90.0, 0.0, 360.0, ""), p("loss_db_m", "Guide loss", "dB/m", 10.0, 0.1, 1000.0, ""), p("split_error", "Coupler error", "", 0.01, 0.0, 0.2, "Deviation of each coupler from an even split."), p("electro_optic", "Electro-optic shifter", "", 0.0, 0.0, 1.0, "Shifts the phase with an electric field instead of heat. Needed in a refrigerator, where glass no longer responds to a heater."), p("p_pi_mw", "Heater power for half a wave", "mW", 20.0, 0.01, 200.0, "At room temperature, without an electro-optic film.")] },
    Entry { kind: Kind::Snspd, name: "Single-photon detector", prefix: "W", summary: "Superconducting nanowire on a waveguide. One photon breaks the superconductivity and gives a pulse",
        pins: &[("opt", "Light in"), ("ro", "Readout")],
        params: &[p("length_um", "Wire length on the guide", "um", 60.0, 20.0, 200.0, "Longer absorbs more light but recovers more slowly."), p("width_nm", "Wire width", "nm", 80.0, 60.0, 200.0, ""), p("tc_k", "Film critical temperature", "K", 10.0, 2.0, 16.0, ""), p("bias", "Bias / switching current", "", 0.9, 0.3, 0.99, ""), p("absorption_db_um", "Absorption", "dB/um", 0.4, 0.01, 2.0, "")] },
    Entry { kind: Kind::Grating, name: "Grating coupler", prefix: "G", summary: "Connects a waveguide to an optical fibre above the chip",
        pins: &[("opt", "Guide")],
        params: &[p("wavelength_nm", "Wavelength", "nm", 1550.0, 600.0, 1700.0, ""), p("loss_db", "Coupling loss", "dB", 2.0, 0.05, 10.0, "")] },
    Entry { kind: Kind::Transducer, name: "Microwave-optical transducer", prefix: "Y", summary: "Turns a microwave photon into a light photon and back, to link chips by fibre",
        pins: &[("mw", "Microwave"), ("opt", "Light")],
        params: &[p("c_em", "Electromechanical cooperativity", "", 1.0, 0.0001, 100.0, "Best when both cooperativities are equal and large."), p("c_om", "Optomechanical cooperativity", "", 0.1, 0.0001, 100.0, "Grows with laser power."), p("extraction", "Port efficiency", "", 0.5, 0.001, 1.0, ""), p("mech_ghz", "Mechanical frequency", "GHz", 5.0, 1.0, 12.0, "")] },
    // ── control electronics ──
    Entry { kind: Kind::ControlCpu, name: "Control processor (RISC-V)", prefix: "U", summary: "Processor chiplet of the RISC-V or Arm Cortex-M class that times pulses and reacts to measurements",
        pins: &[("p1", "Port 1"), ("p2", "Port 2"), ("p3", "Port 3"), ("p4", "Port 4"), ("bus", "Bus to drivers"), ("host", "Host link")],
        params: &[p("side_um", "Chiplet side", "um", 1500.0, 600.0, 10000.0, ""), p("cores", "Cores", "", 1.0, 1.0, 64.0, ""), p("clock_mhz", "Clock", "MHz", 200.0, 1.0, 2000.0, ""), p("supply_v", "Supply voltage", "V", 0.6, 0.3, 1.2, ""),
            p("cap_pf", "Switched capacitance per core", "pF", 40.0, 1.0, 1000.0, "Energy per cycle is this times the voltage squared."), p("leak_uw", "Leakage at room temperature", "uW", 50.0, 0.0, 100000.0, "Per core. It almost vanishes when cold.")] },
    Entry { kind: Kind::PulseDriver, name: "Pulse driver", prefix: "V", summary: "Digital-to-analogue converters and mixers that make the qubit pulses close to the chip",
        pins: &[("p1", "Output 1"), ("p2", "Output 2"), ("p3", "Output 3"), ("p4", "Output 4"), ("bus", "Bus from processor")],
        params: &[p("side_um", "Chiplet side", "um", 1200.0, 600.0, 10000.0, ""), p("bits", "Resolution", "bit", 12.0, 4.0, 16.0, ""), p("rate_gsps", "Sample rate", "GS/s", 2.0, 0.1, 20.0, ""), p("power_mw", "Power per output", "mW", 4.0, 0.001, 500.0, "Published cryogenic controllers use 2 to 25 mW per qubit."), p("jitter_fs", "Clock jitter", "fs", 100.0, 1.0, 10000.0, "")] },
    Entry { kind: Kind::Digitizer, name: "Readout digitizer", prefix: "H", summary: "Amplifier and analogue-to-digital converter for the readout signal",
        pins: &[("in", "Signal in"), ("bus", "Bus to processor")],
        params: &[p("side_um", "Chiplet side", "um", 1200.0, 600.0, 10000.0, ""), p("bits", "Resolution", "bit", 8.0, 1.0, 14.0, ""), p("rate_gsps", "Sample rate", "GS/s", 1.0, 0.1, 20.0, ""), p("noise_k", "Noise temperature", "K", 4.0, 0.05, 300.0, ""), p("power_mw", "Power", "mW", 10.0, 0.001, 1000.0, "")] },
];
pub fn is_tunable(c: &Component) -> bool {
    c.kind == Kind::Coupler || (c.kind == Kind::Xmon && param(c, "tunable") >= 0.5)
}
pub fn entry(k: Kind) -> &'static Entry {
    LIBRARY.iter().find(|e| e.kind == k).unwrap()
}
pub fn param(c: &Component, key: &str) -> f64 {
    c.params.get(key).copied().unwrap_or_else(|| entry(c.kind).params.iter().find(|p| p.key == key).expect("known key").default)
}
pub fn check_params(c: &Component) -> Result<()> {
    for (k, v) in &c.params {
        match entry(c.kind).params.iter().find(|p| p.key == k) {
            None => return bad(format!("{}: unknown parameter '{k}'", c.id)),
            Some(s) if *v < s.min || *v > s.max => return bad(format!("{}: {} = {v} is outside {} to {} {}", c.id, s.label, s.min, s.max, s.unit)),
            _ => {}
        }
    }
    Ok(())
}

pub type Poly = Vec<[f64; 2]>;
#[derive(Debug, Clone)]
pub struct Pin {
    pub name: &'static str,
    pub at: [f64; 2],
    /// Outward direction in degrees.
    pub dir: i32,
}
#[derive(Debug, Clone)]
pub struct Junction {
    /// Points on the two electrodes' base-metal landing areas and the nets expected there ("" = ground).
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub nets: [String; 2],
    /// Side of the square overlap, um.
    pub side: f64,
    pub at: [f64; 2],
    /// Junctions in series; more than one for an array.
    pub count: usize,
}
#[derive(Debug, Clone, Default)]
pub struct FieldProblem {
    /// First one (Xmon) or two (pocket) entries are the qubit islands.
    pub names: Vec<String>,
    pub conductors: Vec<Vec<Rect>>,
    pub etch: Vec<Rect>,
    pub frame: Rect,
}
#[derive(Debug, Clone, Default)]
pub struct Cell {
    /// Drawn metal: (local net, polygon). The net is a pin name, or "island", "pad1" and so on.
    pub metal: Vec<Poly>,
    pub gap: Vec<Poly>,
    pub extra: Vec<(Purpose, Poly)>,
    pub pins: Vec<Pin>,
    pub probes: Vec<(String, [f64; 2])>,
    pub junctions: Vec<Junction>,
    pub field: Option<FieldProblem>,
    /// Occupied area when it is larger than the openings in the metal.
    pub outline: Option<Poly>,
}

fn r2p(r: &Rect) -> Poly {
    rect(r[0], r[1], r[2], r[3])
}

/// Where junctions attach: point on the edge of the first electrode, unit direction to the second, distance.
#[derive(Debug, Clone, Copy)]
pub struct JjSite {
    pub at: [f64; 2],
    pub dir: [f64; 2],
    pub gap: f64,
}
/// Demonstration cross-type junction: two fingers of width `side` cross at right angles.
pub fn junction(cell: &mut Cell, s: JjSite, side: f64, nets: [String; 2]) {
    let g = s.gap;
    let m = g / 2.0;
    let map = |u: f64, v: f64| [s.at[0] + s.dir[0] * u - s.dir[1] * v, s.at[1] + s.dir[1] * u + s.dir[0] * v];
    let mut add = |l: Purpose, r: Rect| {
        let q = rect(r[0], r[1], r[2], r[3]).iter().map(|p| map(p[0], p[1])).collect();
        cell.extra.push((l, q));
    };
    add(Purpose::JjBottom, [-6.0, -4.0, 3.0, 4.0]);
    add(Purpose::JjBottom, [2.5, -1.0, m - 2.0, 1.0]);
    add(Purpose::JjBottom, [m - 2.5, -side / 2.0, m + 2.0, side / 2.0]);
    add(Purpose::JjTop, [g - 3.0, -4.0, g + 6.0, 7.0]);
    add(Purpose::JjTop, [m - 1.0, 5.0, g - 2.5, 7.0]);
    add(Purpose::JjTop, [m - side / 2.0, -2.0, m + side / 2.0, 5.5]);
    cell.junctions.push(Junction { a: map(-3.0, 0.0), b: map(g + 3.0, 0.0), nets, side, at: map(m, 0.0), count: 1 });
}
/// Chain of `n` junctions of the given side between two pads that face each other across `gap` at x = `x`, folded into a row
/// of vertical runs. The islands alternate between the two evaporation layers.
pub fn array(cell: &mut Cell, x: f64, gap: f64, n: usize, side: f64, nets: [String; 2]) {
    let y0 = -gap / 2.0;
    // the chain starts on the lower pad and ends on the upper one after an odd number of runs
    let (pitch, room) = (side + 0.5, gap - 12.0);
    let per = ((room / pitch).floor() as usize).max(1);
    let mut runs = n.div_ceil(per);
    if runs % 2 == 0 { runs += 1; }
    let dx = side + 3.0;
    let h = room / 2.0;
    let mut pts = vec![[x, y0 - 3.0]];
    for i in 0..runs {
        let xi = x + i as f64 * dx;
        let (a, b) = if i % 2 == 0 { (-h, h) } else { (h, -h) };
        pts.push([xi, a]);
        pts.push([xi, b]);
    }
    pts.push([x + (runs - 1) as f64 * dx, gap / 2.0 + 3.0]);
    let end = pts[pts.len() - 1];
    // walk along the chain and lay down islands
    let total: f64 = pts.windows(2).map(|w| (w[1][0] - w[0][0]).abs() + (w[1][1] - w[0][1]).abs()).sum();
    let step = total / (n as f64 + 1.0);
    let point = |s: f64| { let mut s = s.clamp(0.0, total); for w in pts.windows(2) { let l = (w[1][0] - w[0][0]).abs() + (w[1][1] - w[0][1]).abs(); if s <= l { return ([w[0][0] + (w[1][0] - w[0][0]) * s / l, w[0][1] + (w[1][1] - w[0][1]) * s / l], w[0][0] != w[1][0]); } s -= l; } (end, false) };
    let hw = side / 2.0;
    for i in 0..=n {
        // neighbours overlap by one junction side
        let (s0, s1) = (i as f64 * step - hw, (i + 1) as f64 * step + hw);
        let layer = if i % 2 == 0 { Purpose::JjBottom } else { Purpose::JjTop };
        let mut s = s0.max(0.0);
        while s < s1.min(total) - 1e-9 {
            let mut corner = 0.0;
            let mut next = s1.min(total);
            for w in pts.windows(2) { corner += (w[1][0] - w[0][0]).abs() + (w[1][1] - w[0][1]).abs(); if corner > s + 1e-9 { next = next.min(corner); break; } }
            let (a, _) = point(s + 1e-9);
            let (b, _) = point(next);
            cell.extra.push((layer, rect(a[0].min(b[0]) - hw, a[1].min(b[1]) - hw, a[0].max(b[0]) + hw, a[1].max(b[1]) + hw)));
            s = next;
        }
    }
    cell.extra.push((Purpose::JjBottom, rect(x - 2.0, y0 - 6.0, x + 2.0, y0 - 1.5)));
    cell.extra.push((Purpose::JjTop, rect(end[0] - 2.0, gap / 2.0 + 1.5, end[0] + 2.0, gap / 2.0 + 6.0)));
    cell.junctions.push(Junction { a: [x, y0 - 3.5], b: [end[0], gap / 2.0 + 3.5], nets, side, at: [x, 0.0], count: n });
}

pub struct XmonGeom {
    pub sites: Vec<JjSite>,
    /// SQUID loop height and distance from the flux wire, um.
    pub loop_h: f64,
    pub flux_r: f64,
}
const LOOP: f64 = 20.0;

/// `used` holds the pins that carry a wire; unused couplers are not drawn, so they add no capacitance.
pub fn xmon(c: &Component, o: &Options, used: &BTreeSet<String>) -> Result<(Cell, XmonGeom)> {
    let q = |k| param(c, k);
    let (l, w, g) = (q("arm_length"), q("arm_width") / 2.0, q("arm_gap"));
    let (cl, s, t, cg) = (q("claw_length"), q("claw_spacing"), 10.0f64, 10.0f64);
    let (cw, gap) = (o.cpw_width / 2.0, o.cpw_gap);
    let tunable = is_tunable(c);
    let edge = l + s + t + cg; // pins sit on this square
    let jy = w + g + 22.0; // junction position along the south arm
    let claw_out = w + s + t + cg; // half width of a claw pocket
    let line_x = claw_out + 4.0 + gap + cw; // first lane beside a claw pocket
    if used.contains("s") && l - cl - cg < jy + if tunable { LOOP } else { 0.0 } + 8.0 {
        return bad(format!("{}: the south claw reaches the junction; lengthen the arms or shorten the claw", c.id));
    }
    if l < jy + LOOP + 8.0 {
        return bad(format!("{}: the arms are too short to hold the junction", c.id));
    }
    let mut cell = Cell::default();
    let mut f = FieldProblem::default();
    let cross: Vec<Rect> = vec![[-l, -w, l, w], [-w, -l, w, l]];
    f.names.push("island".into());
    f.conductors.push(cross);
    f.etch = vec![[-l - g, -w - g, l + g, w + g], [-w - g, -l - g, w + g, l + g]];
    cell.probes.push(("island".into(), [0.0, 0.0]));
    // coupler claws, drawn for north and rotated
    for (name, rot) in [("n", 0), ("w", 90), ("s", 180), ("e", 270)] {
        if !used.contains(name) {
            continue;
        }
        let turn = |r: Rect| -> Rect {
            let pl = crate::geom::Place { x: 0.0, y: 0.0, rot };
            let (a, b) = (pl.at([r[0], r[1]]), pl.at([r[2], r[3]]));
            [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
        };
        let h = w + s + t;
        let mut m = vec![turn([-h, l + s, h, l + s + t]), turn([-cw, l + s + t, cw, edge])];
        if cl > 0.0 {
            m.push(turn([w + s, l - cl, h, l + s]));
            m.push(turn([-h, l - cl, -w - s, l + s]));
        }
        f.etch.push(turn([-claw_out, l - cl - cg, claw_out, edge]));
        f.names.push(name.into());
        f.conductors.push(m);
        let pl = crate::geom::Place { x: 0.0, y: 0.0, rot };
        cell.pins.push(Pin { name, at: pl.at([0.0, edge]), dir: (90 + rot) % 360 });
        cell.probes.push((name.into(), pl.at([0.0, l + s + t / 2.0])));
    }
    // readout pad in the north-east quadrant
    if used.contains("ro") {
        let (rs, rl) = (q("readout_spacing"), q("readout_length"));
        let x0 = w + rs;
        let x1 = (x0 + 40.0).max(line_x + cw);
        let y1 = x0 + rl;
        if y1 + cg > edge - 5.0 {
            return bad(format!("{}: the readout pad is longer than the arm", c.id));
        }
        if used.contains("e") && x1 + cg > l - cl - cg && x0 < claw_out {
            return bad(format!("{}: the readout pad touches the east claw", c.id));
        }
        if used.contains("n") && y1 + 4.0 > l - cl {
            return bad(format!("{}: the readout pad touches the north claw; shorten one of them", c.id));
        }
        let xc = x1 - cw;
        f.conductors.push(vec![[x0, x0, x1, y1], [xc - cw, y1, xc + cw, edge]]);
        f.names.push("ro".into());
        f.etch.push([x0 - cg, x0 - cg, x1 + cg, y1 + cg]);
        f.etch.push([xc - cw - gap, y1, xc + cw + gap, edge]);
        cell.pins.push(Pin { name: "ro", at: [xc, edge], dir: 90 });
        cell.probes.push(("ro".into(), [(x0 + x1) / 2.0, (x0 + y1) / 2.0]));
    }
    if used.contains("drive") {
        // the tip sits on the diagonal, equally far from the south and west arms
        let line_x = line_x.max(w + g + q("drive_distance") + gap + cw);
        let tip = -(w + g + q("drive_distance") + gap);
        if -tip > edge - 20.0 {
            return bad(format!("{}: the drive distance puts the drive tip outside the qubit cell", c.id));
        }
        f.conductors.push(vec![[-line_x - cw, -edge, -line_x + cw, tip]]);
        f.names.push("drive".into());
        f.etch.push([-line_x - cw - gap, -edge, -line_x + cw + gap, tip + gap]);
        cell.pins.push(Pin { name: "drive", at: [-line_x, -edge], dir: 270 });
        cell.probes.push(("drive".into(), [-line_x, (tip - edge) / 2.0]));
    }
    let metal: Vec<Rect> = f.conductors.iter().flatten().copied().collect();
    let fx = line_x.max(w + g + 4.0 + gap + cw);
    if tunable && used.contains("flux") {
        let tip = -(w + g + 10.0);
        // shorted end: metal and gap stop together; the marker lets connectivity extraction see the line as its own net
        f.etch.push([fx - cw - gap, -edge, fx - cw, tip]);
        f.etch.push([fx + cw, -edge, fx + cw + gap, tip]);
        cell.metal.push(rect(fx - cw, -edge, fx + cw, tip));
        cell.extra.push((Purpose::LvsCut, rect(fx - cw - gap, tip - 1.0, fx + cw + gap, tip)));
        cell.pins.push(Pin { name: "flux", at: [fx, -edge], dir: 270 });
        cell.probes.push(("flux".into(), [fx, (tip - edge) / 2.0]));
    }
    cell.gap = f.etch.iter().map(r2p).collect();
    cell.metal.extend(metal.iter().map(r2p));
    f.frame = [-edge - 110.0, -edge - 110.0, edge + 110.0, edge + 110.0];
    // the field problem ends at the pins; let its line ends see ground instead of an open frame
    cell.field = Some(f);
    let site = |y: f64| JjSite { at: [w, -y], dir: [1.0, 0.0], gap: g };
    let sites = if tunable { vec![site(jy), site(jy + LOOP)] } else { vec![site(jy)] };
    Ok((cell, XmonGeom { sites, loop_h: LOOP, flux_r: fx - w - g }))
}

pub fn pocket(c: &Component, o: &Options, used: &BTreeSet<String>) -> Result<(Cell, Vec<JjSite>)> {
    let q = |k| param(c, k);
    let (pw, ph, g) = (q("pad_width") / 2.0, q("pad_height"), q("pad_gap") / 2.0);
    let (cpw, cs, m) = (q("coupler_width") / 2.0, q("coupler_spacing"), q("pocket_margin"));
    let (cw, gap, ch) = (o.cpw_width / 2.0, o.cpw_gap, 20.0);
    let (hx, hy) = (pw + m, g + ph + cs + ch + 25.0);
    let xc = (pw - cpw).max(cpw + 15.0);
    if xc + cpw + 10.0 > hx {
        return bad(format!("{}: the coupling pads do not fit in the pocket", c.id));
    }
    let mut cell = Cell::default();
    let mut f = FieldProblem {
        names: vec!["pad1".into(), "pad2".into()],
        conductors: vec![vec![[-pw, g, pw, g + ph]], vec![[-pw, -g - ph, pw, -g]]],
        etch: vec![[-hx, -hy, hx, hy]],
        frame: [-hx - 130.0, -hy - 110.0, hx + 110.0, hy + 110.0],
    };
    cell.probes.push(("pad1".into(), [pw / 2.0, g + ph / 2.0]));
    cell.probes.push(("pad2".into(), [pw / 2.0, -g - ph / 2.0]));
    for (name, sx, sy) in [("ro", 1.0, 1.0), ("nw", -1.0, 1.0), ("se", 1.0, -1.0), ("sw", -1.0, -1.0)] {
        if !used.contains(name) {
            continue;
        }
        let y0 = g + ph + cs;
        let r = |a: Rect| -> Rect { [a[0], a[1].min(a[3]), a[2], a[1].max(a[3])] };
        f.conductors.push(vec![r([sx * xc - cpw, sy * y0, sx * xc + cpw, sy * (y0 + ch)]), r([sx * xc - cw, sy * (y0 + ch), sx * xc + cw, sy * hy])]);
        f.names.push(name.into());
        cell.pins.push(Pin { name, at: [sx * xc, sy * hy], dir: if sy > 0.0 { 90 } else { 270 } });
        cell.probes.push((name.into(), [sx * xc, sy * (y0 + ch / 2.0)]));
    }
    if used.contains("drive") {
        let tip = -hx - q("drive_distance") - gap;
        let end = tip - 40.0;
        f.conductors.push(vec![[end, -cw, tip, cw]]);
        f.names.push("drive".into());
        f.etch.push([end, -cw - gap, tip + gap, cw + gap]);
        f.frame[0] = end - 90.0;
        cell.pins.push(Pin { name: "drive", at: [end, 0.0], dir: 180 });
        cell.probes.push(("drive".into(), [tip - 20.0, 0.0]));
    }
    cell.metal = f.conductors.iter().flatten().map(r2p).collect();
    cell.gap = f.etch.iter().map(r2p).collect();
    cell.field = Some(f);
    Ok((cell, vec![JjSite { at: [0.0, -g], dir: [0.0, 1.0], gap: 2.0 * g }]))
}

/// Centre line of the resonator: shorted coupler at the top, meander below, exit at x = 0.
pub fn resonator_path(coupler: f64, pitch: f64, runs: usize, a: f64, flip: bool) -> Vec<[f64; 2]> {
    let h = coupler / 2.0;
    let mut p = vec![[-h, 0.0], [h, 0.0]];
    let mut x = h;
    for i in 1..=runs {
        let y = -(i as f64) * pitch;
        p.push([x, y]);
        x = if i == runs { 0.0 } else if i % 2 == 1 { -a } else { a };
        p.push([x, y]);
    }
    p.push([0.0, -((runs + 1) as f64) * pitch]);
    if flip {
        p.iter_mut().for_each(|q| q[0] = -q[0]);
    }
    p
}

pub fn simple(c: &Component, o: &Options) -> Cell {
    let q = |k| param(c, k);
    let (cw, gap) = (o.cpw_width / 2.0, o.cpw_gap);
    let mut cell = Cell::default();
    match c.kind {
        Kind::Feedline => {
            let h = q("length") / 2.0;
            cell.pins = vec![Pin { name: "a", at: [-h, 0.0], dir: 180 }, Pin { name: "b", at: [h, 0.0], dir: 0 }];
        }
        Kind::Launchpad => {
            let (h, t) = (q("pad") / 2.0, q("taper"));
            let pg = q("pad") * gap / o.cpw_width;
            cell.metal.push(vec![[-h, -h], [h, -h], [h + t, -cw], [h + t, cw], [h, h], [-h, h]]);
            let e = h + pg;
            cell.gap.push(vec![[-h - pg, -e], [h, -e], [h + t, -cw - gap], [h + t, cw + gap], [h, e], [-h - pg, e]]);
            cell.pins.push(Pin { name: "c", at: [h + t, 0.0], dir: 0 });
            cell.probes.push(("c".into(), [0.0, 0.0]));
        }
        Kind::Bump => {
            let (h, g) = (q("pad") / 2.0, q("gap"));
            cell.metal.push(rect(-h, -h, h, h));
            cell.metal.push(rect(h, -cw, h + g, cw));
            cell.gap.push(rect(-h - g, -h - g, h + g, h + g));
            let r = h * 0.6;
            cell.extra.push((Purpose::BumpPad, (0..32).map(|i| { let a = i as f64 * std::f64::consts::PI / 16.0; [r * a.cos(), r * a.sin()] }).collect()));
            cell.pins.push(Pin { name: "c", at: [h + g, 0.0], dir: 0 });
            cell.probes.push(("c".into(), [0.0, 0.0]));
        }
        Kind::JjTest => {
            let (n, pad) = (q("count").round() as usize, q("pad"));
            let (g, step) = (24.0, pad + 60.0);
            for i in 0..n {
                let y = (i as f64 - (n as f64 - 1.0) / 2.0) * step;
                cell.gap.push(rect(-g / 2.0 - pad - 20.0, y - pad / 2.0 - 20.0, g / 2.0 + pad + 20.0, y + pad / 2.0 + 20.0));
                for (s, k) in [(-1.0, 'a'), (1.0, 'b')] {
                    cell.metal.push(rect(s * g / 2.0, y - pad / 2.0, s * (g / 2.0 + pad), y + pad / 2.0));
                    cell.probes.push((format!("{k}{}", i + 1), [s * (g / 2.0 + pad / 2.0), y]));
                }
                let k = if n > 1 { 0.8 + 0.4 * i as f64 / (n - 1) as f64 } else { 1.0 };
                let site = JjSite { at: [-g / 2.0, y], dir: [1.0, 0.0], gap: g };
                junction(&mut cell, site, (q("width_nm") * k).round() / 1000.0, [format!("a{}", i + 1), format!("b{}", i + 1)]);
            }
        }
        Kind::Mark => {
            let (h, w) = (q("size") / 2.0, q("line") / 2.0);
            cell.gap.push(rect(-h - 20.0, -h - 20.0, h + 20.0, h + 20.0));
            cell.extra.push((Purpose::Mark, rect(-h, -w, h, w)));
            cell.extra.push((Purpose::Mark, rect(-w, -h, w, h)));
        }
        _ => unreachable!("handled by its own function"),
    }
    cell
}
