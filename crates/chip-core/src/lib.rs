//! Design document, process description, constants and digests. No geometry and no physics here.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub mod sqc;

/// CODATA 2018 constants, SI units.
pub mod consts {
    pub const H: f64 = 6.626_070_15e-34;
    pub const HBAR: f64 = H / (2.0 * std::f64::consts::PI);
    pub const E: f64 = 1.602_176_634e-19;
    pub const KB: f64 = 1.380_649e-23;
    pub const EPS0: f64 = 8.854_187_812_8e-12;
    pub const MU0: f64 = 1.256_637_062_12e-6;
    pub const C: f64 = 299_792_458.0;
    pub const PHI0: f64 = H / (2.0 * E);
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChipError {
    Invalid(String),
    Unsupported(String),
}
impl std::fmt::Display for ChipError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ChipError::Invalid(s) => write!(f, "invalid design: {s}"),
            ChipError::Unsupported(s) => write!(f, "unsupported: {s}"),
        }
    }
}
impl std::error::Error for ChipError {}
pub type Result<T> = std::result::Result<T, ChipError>;
pub fn bad<T>(s: impl Into<String>) -> Result<T> {
    Err(ChipError::Invalid(s.into()))
}

pub const SCHEMA_VERSION: &str = "1.0.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Xmon,
    Pocket,
    Resonator,
    Feedline,
    Launchpad,
    Bump,
    JjTest,
    Mark,
    /// Shape that the user brought along; its outline is in `Design::shapes`.
    Shape,
    // more superconducting circuits
    Concentric,
    Capacitor,
    Coupler,
    Fluxonium,
    CatQubit,
    // semiconductor and topological
    SpinArray,
    Donor,
    Tetron,
    // atoms and defects
    IonTrap,
    AtomArray,
    ColorCenter,
    // light
    PhotonSource,
    PairSource,
    Mzi,
    Snspd,
    Grating,
    Transducer,
    // control electronics
    ControlCpu,
    PulseDriver,
    Digitizer,
}
impl Kind {
    /// Transmon whose frequency the user chooses.
    pub fn is_qubit(self) -> bool {
        matches!(self, Kind::Xmon | Kind::Pocket | Kind::Concentric)
    }
    /// Shares the cross-shaped cell.
    pub fn is_cross(self) -> bool {
        matches!(self, Kind::Xmon | Kind::Coupler)
    }
    /// Holds one or more qubits of any technology.
    pub fn holds_qubits(self) -> bool {
        self.is_qubit() || matches!(self, Kind::Fluxonium | Kind::CatQubit | Kind::SpinArray | Kind::Donor | Kind::Tetron | Kind::IonTrap | Kind::AtomArray | Kind::ColorCenter)
    }
    pub fn is_control(self) -> bool {
        matches!(self, Kind::ControlCpu | Kind::PulseDriver | Kind::Digitizer)
    }
    pub fn modality(self) -> &'static str {
        use Kind::*;
        match self {
            Xmon | Pocket | Resonator | Feedline | JjTest | Shape | Concentric | Capacitor | Coupler | Fluxonium | CatQubit => "superconducting",
            SpinArray | Donor => "spin",
            Tetron => "topological",
            IonTrap => "ion",
            AtomArray => "atom",
            ColorCenter => "defect",
            PhotonSource | PairSource | Mzi | Snspd | Grating | Transducer => "photonic",
            ControlCpu | PulseDriver | Digitizer => "control",
            Launchpad | Bump | Mark => "support",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub kind: Kind,
    /// Position of the cell origin on the die in micrometres. The die spans (0,0) to (width,height).
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub rot: i32,
    /// Name of the drawing, for parts of kind `shape`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<String>,
    /// Only values that differ from the library default need to be present.
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord, Hash)]
#[serde(deny_unknown_fields)]
pub struct PinRef {
    pub c: String,
    pub p: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire {
    pub id: String,
    pub a: PinRef,
    pub b: PinRef,
    /// Fixed waypoints in micrometres between the two pins. Empty means: route automatically.
    #[serde(default)]
    pub path: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessRef {
    pub id: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operating {
    /// Temperature of the plate that holds the chip, kelvin.
    pub stage_temperature_k: f64,
    /// Static magnetic field at the chip, tesla.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub magnetic_field_t: f64,
}
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
/// How many of these chips make up a machine, and how it is wired and cooled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemPlan {
    pub physical_qubits: u64,
    /// "direct": every line from room temperature. "multiplexed": shared lines. "cryo_cmos": controllers at 4 K.
    pub wiring: String,
    /// Error probability of a two-qubit gate used for the error-correction estimate.
    pub gate_error: f64,
    /// Wanted error probability of one logical qubit per correction round.
    pub logical_error: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Die {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Options {
    pub ground_bridges: bool,
    pub flux_holes: bool,
    pub corner_marks: bool,
    pub cpw_width: f64,
    pub cpw_gap: f64,
    pub bend_radius: f64,
    /// Second chip that faces this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flip_chip: Option<FlipChip>,
}
/// A grounded chip lies face down over the inner part of the die, held at a distance by indium bumps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FlipChip {
    /// Vacuum between the two metal faces.
    pub gap_um: f64,
    /// Rim of the die that stays uncovered, for bond pads.
    pub margin_um: f64,
    /// Distance between ground bumps.
    pub bump_pitch_um: f64,
}
impl Default for FlipChip {
    fn default() -> Self { FlipChip { gap_um: 8.0, margin_um: 760.0, bump_pitch_um: 300.0 } }
}
pub const MAX_DRAWING_UM: f64 = 10_000.0;
pub const MAX_DRAWING_POINTS: usize = 20_000;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawingPin {
    /// p1 to p8.
    pub p: String,
    pub x: f64,
    pub y: f64,
    /// Direction in which the line leaves, degrees.
    pub dir: i32,
}
/// Outline of a user's own part in the base metal, micrometres around its centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawing {
    /// Where it comes from, such as a file name.
    #[serde(default)]
    pub source: String,
    /// Polygons where the metal is removed.
    pub etch: Vec<Vec<[f64; 2]>>,
    #[serde(default)]
    pub pins: Vec<DrawingPin>,
}
impl Default for Options {
    fn default() -> Self {
        Options { ground_bridges: true, flux_holes: true, corner_marks: true, cpw_width: 10.0, cpw_gap: 6.0, bend_radius: 40.0, flip_chip: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub schema_version: String,
    pub project_id: String,
    pub name: String,
    pub technology: String,
    pub process: ProcessRef,
    pub operating: Operating,
    pub die: Die,
    #[serde(default)]
    pub options: Options,
    #[serde(default)]
    pub components: Vec<Component>,
    #[serde(default)]
    pub wires: Vec<Wire>,
    /// Drawings used by parts of kind `shape`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shapes: BTreeMap<String, Drawing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<SystemPlan>,
}

pub const TRANSMON: &str = "superconducting_transmon";
pub const HYBRID: &str = "hybrid";

pub fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl Design {
    pub fn blank(id: &str, name: &str, width: f64, height: f64) -> Design {
        Design {
            schema_version: SCHEMA_VERSION.into(),
            project_id: id.into(),
            name: name.into(),
            technology: "superconducting_transmon".into(),
            process: ProcessRef { id: "sansqrit-demo-al".into(), revision: "1".into() },
            operating: Operating { stage_temperature_k: 0.015, magnetic_field_t: 0.0 },
            die: Die { width, height },
            options: Options::default(),
            components: vec![],
            wires: vec![],
            shapes: BTreeMap::new(),
            system: None,
        }
    }
    pub fn blank_hybrid(id: &str, name: &str, width: f64, height: f64) -> Design {
        Design { technology: HYBRID.into(), process: ProcessRef { id: "sansqrit-demo-hybrid".into(), revision: "1".into() }, ..Design::blank(id, name, width, height) }
    }
    pub fn from_json(s: &str) -> Result<Design> {
        let v: serde_json::Value = serde_json::from_str(s).map_err(|e| ChipError::Invalid(e.to_string()))?;
        let ver = v.get("schema_version").and_then(|x| x.as_str()).unwrap_or("");
        if ver.split('.').next() != Some("1") {
            return Err(ChipError::Unsupported(format!("schema version '{ver}'; this build reads 1.x")));
        }
        let d: Design = serde_json::from_value(v).map_err(|e| ChipError::Invalid(e.to_string()))?;
        d.validate()?;
        Ok(d)
    }
    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }
    /// Structural checks that must hold before any geometry is generated.
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.project_id) {
            return bad("project_id may contain only letters, digits, '-' and '_' (64 at most)");
        }
        let hybrid = self.technology == HYBRID;
        if !hybrid && self.technology != TRANSMON {
            return Err(ChipError::Unsupported(format!("technology '{}'; use '{TRANSMON}' or '{HYBRID}'", self.technology)));
        }
        let t = self.operating.stage_temperature_k;
        let top = if hybrid { 400.0 } else { 1.0 };
        if !(t.is_finite() && (0.001..=top).contains(&t)) {
            return bad(format!("stage temperature must be between 0.001 K and {top} K for a {} design; this field is in kelvin, not millikelvin", self.technology));
        }
        let b = self.operating.magnetic_field_t;
        if !(b.is_finite() && (0.0..=15.0).contains(&b)) {
            return bad("the magnetic field must be between 0 and 15 tesla");
        }
        if let Some(s) = &self.system {
            if !(1..=100_000_000).contains(&s.physical_qubits) || !["direct", "multiplexed", "cryo_cmos"].contains(&s.wiring.as_str()) || !(1e-7..0.5).contains(&s.gate_error) || !(1e-30..0.5).contains(&s.logical_error) {
                return bad("system plan: 1 to 100 million qubits, wiring direct, multiplexed or cryo_cmos, errors between 0 and 0.5");
            }
        }
        for (n, v) in [("width", self.die.width), ("height", self.die.height)] {
            if !(v.is_finite() && (1000.0..=300_000.0).contains(&v)) {
                return bad(format!("die {n} must be between 1000 and 300000 micrometres"));
            }
        }
        let o = &self.options;
        for (n, v, lo, hi) in [("cpw_width", o.cpw_width, 1.0, 100.0), ("cpw_gap", o.cpw_gap, 1.0, 100.0), ("bend_radius", o.bend_radius, 5.0, 1000.0)] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return bad(format!("{n} must be between {lo} and {hi} micrometres"));
            }
        }
        if let Some(f) = &o.flip_chip {
            for (n, v, lo, hi) in [("gap", f.gap_um, 1.0, 100.0), ("margin", f.margin_um, 200.0, 20_000.0), ("bump pitch", f.bump_pitch_um, 60.0, 5000.0)] {
                if !(v.is_finite() && (lo..=hi).contains(&v)) { return bad(format!("flip chip: the {n} must be between {lo} and {hi} micrometres")); }
            }
            if self.die.width.min(self.die.height) - 2.0 * f.margin_um < 500.0 { return bad("flip chip: the margin leaves no room for the facing chip"); }
        }
        for (name, s) in &self.shapes {
            if !valid_id(name) { return bad(format!("the drawing name '{name}' may contain only letters, digits, '-' and '_'")); }
            let far = |v: f64| !v.is_finite() || v.abs() > MAX_DRAWING_UM;
            if s.etch.is_empty() || s.etch.iter().any(|p| p.len() < 3) || s.etch.iter().map(|p| p.len()).sum::<usize>() > MAX_DRAWING_POINTS || s.etch.iter().flatten().flatten().any(|v| far(*v)) {
                return bad(format!("drawing {name}: give 1 or more polygons with at least 3 corners each, {MAX_DRAWING_POINTS} corners at most, within {MAX_DRAWING_UM} um"));
            }
            let mut seen = HashSet::new();
            if s.pins.iter().any(|p| far(p.x) || far(p.y) || ![0, 90, 180, 270].contains(&p.dir) || !seen.insert(&p.p)) {
                return bad(format!("drawing {name}: every pin needs its own name, a position and a direction of 0, 90, 180 or 270"));
            }
        }
        let mut ids = HashSet::new();
        for c in &self.components {
            if !valid_id(&c.id) || !ids.insert(c.id.as_str()) {
                return bad(format!("component id '{}' is not valid or is used twice", c.id));
            }
            if ![0, 90, 180, 270].contains(&c.rot) {
                return bad(format!("{}: rotation must be 0, 90, 180 or 270", c.id));
            }
            if !(c.x.is_finite() && c.y.is_finite() && c.x.abs() < 1e6 && c.y.abs() < 1e6) {
                return bad(format!("{}: position is out of range", c.id));
            }
            if !hybrid && !matches!(c.kind.modality(), "superconducting" | "support") {
                return bad(format!("{}: this component needs a design with technology '{HYBRID}'", c.id));
            }
            match (&c.shape, c.kind) {
                (Some(s), Kind::Shape) if self.shapes.contains_key(s) => {}
                (Some(s), Kind::Shape) => return bad(format!("{}: the design has no drawing '{s}'", c.id)),
                (None, Kind::Shape) => return bad(format!("{}: name its drawing in \"shape\"", c.id)),
                (Some(_), _) => return bad(format!("{}: only parts of kind shape have a drawing", c.id)),
                _ => {}
            }
            if c.params.values().any(|v| !v.is_finite()) {
                return bad(format!("{}: a parameter is not a finite number", c.id));
            }
        }
        let mut wids = HashSet::new();
        let mut used = HashSet::new();
        for w in &self.wires {
            if !valid_id(&w.id) || !wids.insert(w.id.as_str()) {
                return bad(format!("wire id '{}' is not valid or is used twice", w.id));
            }
            for p in [&w.a, &w.b] {
                if !ids.contains(p.c.as_str()) {
                    return bad(format!("wire {} refers to a missing component '{}'", w.id, p.c));
                }
                if !used.insert(p) {
                    return bad(format!("pin {}.{} has two wires; a pin takes one", p.c, p.p));
                }
            }
            if w.path.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1e6) {
                return bad(format!("wire {}: a waypoint is out of range", w.id));
            }
        }
        Ok(())
    }
    /// Canonical bytes: struct fields in declaration order, maps sorted, shortest round-trip floats.
    pub fn canonical(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a validated design serialises")
    }
    pub fn digest(&self) -> String {
        sha256(&self.canonical())
    }
}

pub fn sha256(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

// ── process description ─────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PdkKind {
    Synthetic,
    Authorized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Die,
    BaseEtch,
    FluxHole,
    JjBottom,
    JjTop,
    BridgePad,
    BridgeSpan,
    BumpPad,
    Mark,
    LvsCut,
    Label,
    // optional: only processes for hybrid chips have these
    Epitaxy,
    Implant,
    Gate,
    Barrier,
    Micromagnet,
    Electrode,
    Waveguide,
    Heater,
    Nanowire,
    Emitter,
    Trench,
    Via,
    Chiplet,
    /// Indium bump between two facing chips.
    FlipBump,
    /// Openings in the ground metal of the facing chip.
    CapEtch,
    /// Outline of the facing chip.
    CapOutline,
}
impl Purpose {
    pub const OPTIONAL: [Purpose; 16] = [Purpose::Epitaxy, Purpose::Implant, Purpose::Gate, Purpose::Barrier, Purpose::Micromagnet, Purpose::Electrode, Purpose::Waveguide,
        Purpose::Heater, Purpose::Nanowire, Purpose::Emitter, Purpose::Trench, Purpose::Via, Purpose::Chiplet, Purpose::FlipBump, Purpose::CapEtch, Purpose::CapOutline];
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub purpose: Purpose,
    pub name: String,
    pub layer: i16,
    pub datatype: i16,
    /// "dark" when drawn shapes are removed material, "clear" when drawn shapes remain, "none" for annotation.
    pub polarity: String,
    /// False for layers that are only used by checks and never sent to a mask.
    pub mask: bool,
    pub color: String,
    /// Smallest width and space on this layer, um. Used for the optional layers; the base metal has its own rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_space: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub min_metal_width: f64,
    pub min_etch_width: f64,
    pub min_jj_width: f64,
    pub edge_clearance: f64,
    pub bridge_span_min: f64,
    pub bridge_span_max: f64,
    pub bridge_pad_min: f64,
    pub jj_contact_overlap: f64,
    pub max_die_width: f64,
    pub max_die_height: f64,
    pub min_bend_radius: f64,
    pub max_unbridged_cpw: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    pub substrate: String,
    pub substrate_er: f64,
    pub substrate_thickness_um: f64,
    pub metal: String,
    pub metal_thickness_nm: f64,
    pub metal_tc_k: f64,
    pub metal_lambda0_nm: f64,
    /// Junction electrode critical temperature.
    pub jj_tc_k: f64,
    /// Critical current density, uA per um^2 (1 uA/um^2 = 100 A/cm^2).
    pub jc_ua_um2: f64,
    /// Specific junction capacitance, fF per um^2.
    pub jj_cap_ff_um2: f64,
    /// Relative spread of junction resistance, one sigma.
    pub sigma_rn: f64,
    /// Interface loss tangent times participation, referred to a 10 um gap.
    pub surface_loss_10um: f64,
    pub substrate_tan_delta: f64,
    /// Quasiparticle density relative to Cooper pairs that remains at low temperature.
    pub xqp: f64,
    /// Flux noise amplitude at 1 Hz in micro flux quanta.
    pub flux_noise_uphi0: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wafer {
    pub diameter_mm: f64,
    pub edge_exclusion_mm: f64,
    pub street_um: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub name: String,
    pub detail: String,
    pub layers: Vec<Purpose>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Authorization {
    pub foundry: String,
    pub agreement_reference: String,
    pub deck_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pdk {
    pub id: String,
    pub revision: String,
    pub name: String,
    pub kind: PdkKind,
    pub notes: Vec<String>,
    pub authorization: Option<Authorization>,
    pub stack: Stack,
    pub rules: Rules,
    pub wafer: Wafer,
    pub layers: Vec<Layer>,
    pub steps: Vec<Step>,
}

impl Pdk {
    pub fn from_json(s: &str) -> Result<Pdk> {
        let p: Pdk = serde_json::from_str(s).map_err(|e| ChipError::Invalid(format!("process file: {e}")))?;
        p.validate()?;
        Ok(p)
    }
    pub fn demo() -> Pdk {
        Pdk::from_json(include_str!("../../../pdk/sansqrit-demo-al.json")).expect("bundled process file is valid")
    }
    pub fn hybrid() -> Pdk {
        Pdk::from_json(include_str!("../../../pdk/sansqrit-demo-hybrid.json")).expect("bundled process file is valid")
    }
    /// The hybrid process plus indium bumps and the metal of a facing chip.
    pub fn flip() -> Pdk {
        Pdk::from_json(include_str!("../../../pdk/sansqrit-demo-flip.json")).expect("bundled process file is valid")
    }
    pub fn bundled() -> Vec<Pdk> {
        vec![Pdk::demo(), Pdk::hybrid(), Pdk::flip()]
    }
    pub fn validate(&self) -> Result<()> {
        if !valid_id(&self.id) || !valid_id(&self.revision) {
            return bad("process id and revision may contain only letters, digits, '-' and '_'");
        }
        use Purpose::*;
        let mut seen = HashSet::new();
        for p in [Die, BaseEtch, FluxHole, JjBottom, JjTop, BridgePad, BridgeSpan, BumpPad, Mark, LvsCut, Label].into_iter().chain(Purpose::OPTIONAL) {
            let l: Vec<_> = self.layers.iter().filter(|l| l.purpose == p).collect();
            if l.is_empty() && Purpose::OPTIONAL.contains(&p) {
                continue;
            }
            if l.len() != 1 {
                return bad(format!("process must map purpose {p:?} exactly once"));
            }
            if !seen.insert((l[0].layer, l[0].datatype)) {
                return bad(format!("layer {}/{} is mapped twice", l[0].layer, l[0].datatype));
            }
            if !(0..=255).contains(&l[0].layer) || !(0..=255).contains(&l[0].datatype) {
                return bad("layer and datatype must be 0 to 255");
            }
            if [l[0].min_width, l[0].min_space].into_iter().flatten().any(|v| !(0.001..=1000.0).contains(&v)) {
                return bad(format!("layer {}: smallest width and space must be 0.001 to 1000 um", l[0].name));
            }
        }
        let s = &self.stack;
        for (n, v, lo, hi) in [
            ("substrate_er", s.substrate_er, 1.0, 30.0),
            ("substrate_thickness_um", s.substrate_thickness_um, 50.0, 2000.0),
            ("metal_thickness_nm", s.metal_thickness_nm, 10.0, 2000.0),
            ("metal_tc_k", s.metal_tc_k, 0.5, 20.0),
            ("metal_lambda0_nm", s.metal_lambda0_nm, 5.0, 2000.0),
            ("jj_tc_k", s.jj_tc_k, 0.5, 20.0),
            ("jc_ua_um2", s.jc_ua_um2, 1e-3, 1e3),
            ("jj_cap_ff_um2", s.jj_cap_ff_um2, 1.0, 500.0),
            ("sigma_rn", s.sigma_rn, 0.0, 0.5),
            ("surface_loss_10um", s.surface_loss_10um, 0.0, 1.0),
            ("substrate_tan_delta", s.substrate_tan_delta, 0.0, 1.0),
            ("xqp", s.xqp, 0.0, 1.0),
            ("flux_noise_uphi0", s.flux_noise_uphi0, 0.0, 1000.0),
        ] {
            if !(v.is_finite() && (lo..=hi).contains(&v)) {
                return bad(format!("process stack value {n} = {v} is outside {lo} to {hi}"));
            }
        }
        if self.steps.iter().flat_map(|s| &s.layers).any(|p| self.find_layer(*p).is_none()) {
            return bad("a process step refers to a layer that the process does not have");
        }
        if self.kind == PdkKind::Authorized {
            match &self.authorization {
                Some(a) if !a.foundry.is_empty() && !a.agreement_reference.is_empty() && a.deck_sha256.len() == 64 && a.deck_sha256.chars().all(|c| c.is_ascii_hexdigit()) => {}
                _ => return bad("an authorized process needs the foundry name, an agreement reference and the 64-digit SHA-256 of its rule deck"),
            }
        }
        Ok(())
    }
    pub fn layer(&self, p: Purpose) -> &Layer {
        self.layers.iter().find(|l| l.purpose == p).expect("validated")
    }
    pub fn find_layer(&self, p: Purpose) -> Option<&Layer> {
        self.layers.iter().find(|l| l.purpose == p)
    }
    pub fn digest(&self) -> String {
        sha256(&serde_json::to_vec(self).expect("process serialises"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_digest_are_stable() {
        let mut d = Design::blank("p1", "Test", 5000.0, 5000.0);
        d.components.push(Component { id: "Q1".into(), kind: Kind::Xmon, x: 1000.1, y: 2.5, rot: 90, shape: None, params: [("gap".to_string(), 20.0)].into() });
        let j = serde_json::to_string_pretty(&d).unwrap();
        let e = Design::from_json(&j).unwrap();
        assert_eq!(d, e);
        assert_eq!(d.digest(), e.digest());
        d.components[0].x += 0.001;
        assert_ne!(d.digest(), e.digest());
    }
    #[test]
    fn negative_inputs_are_rejected() {
        let d = Design::blank("p1", "Test", 5000.0, 5000.0);
        let with = |f: &dyn Fn(&mut Design)| { let mut x = d.clone(); f(&mut x); Design::from_json(&serde_json::to_string(&x).unwrap()).is_err() };
        assert!(with(&|x| x.schema_version = "2.0.0".into()));
        assert!(with(&|x| x.operating.stage_temperature_k = 15.0)); // millikelvin typed as kelvin
        assert!(with(&|x| x.project_id = "../evil".into()));
        assert!(with(&|x| x.wires.push(Wire { id: "w".into(), a: PinRef { c: "A".into(), p: "n".into() }, b: PinRef { c: "B".into(), p: "n".into() }, path: vec![] })));
        assert!(!with(&|_| ()));
    }
    #[test]
    fn authorized_process_needs_evidence() {
        let mut p = Pdk::demo();
        p.kind = PdkKind::Authorized;
        assert!(p.validate().is_err());
        p.authorization = Some(Authorization { foundry: "F".into(), agreement_reference: "A-1".into(), deck_sha256: "a".repeat(64) });
        assert!(p.validate().is_ok());
        p.layers.pop();
        assert!(p.validate().is_err());
    }
    #[test]
    fn hybrid_designs_open_the_wider_range() {
        let mut d = Design::blank_hybrid("p", "P", 5000.0, 5000.0);
        d.operating.stage_temperature_k = 300.0;
        d.components.push(Component { id: "T1".into(), kind: Kind::IonTrap, x: 1000.0, y: 1000.0, rot: 0, shape: None, params: Default::default() });
        assert!(d.validate().is_ok());
        d.technology = TRANSMON.into();
        assert!(d.validate().is_err());
        d.operating.stage_temperature_k = 0.02;
        assert!(d.validate().is_err());
        assert!(Pdk::hybrid().find_layer(Purpose::Waveguide).is_some() && Pdk::demo().find_layer(Purpose::Waveguide).is_none());
        // files of earlier versions keep their digest: new fields stay out of the text while unused
        assert!(!String::from_utf8(Design::blank("p", "P", 5000.0, 5000.0).canonical()).unwrap().contains("magnetic"));
        let mut d = Design::blank("p", "P", 5000.0, 5000.0);
        d.components.push(Component { id: "Q1".into(), kind: Kind::Xmon, x: 1000.0, y: 1000.0, rot: 0, shape: None, params: Default::default() });
        let t = String::from_utf8(d.canonical()).unwrap();
        assert!(!t.contains("shape") && !t.contains("flip"), "{t}");
    }
    #[test]
    fn drawings_and_facing_chips_are_checked() {
        let mut d = Design::blank("p", "P", 5000.0, 5000.0);
        d.components.push(Component { id: "S1".into(), kind: Kind::Shape, x: 1000.0, y: 1000.0, rot: 0, shape: Some("pad".into()), params: Default::default() });
        assert!(d.validate().is_err());
        d.shapes.insert("pad".into(), Drawing { source: String::new(), etch: vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]], pins: vec![] });
        assert!(d.validate().is_ok());
        d.options.flip_chip = Some(FlipChip::default());
        assert_eq!(Design::from_json(&serde_json::to_string(&d).unwrap()).unwrap(), d);
        d.options.flip_chip = Some(FlipChip { margin_um: 2400.0, ..Default::default() });
        assert!(d.validate().is_err());
    }
}
