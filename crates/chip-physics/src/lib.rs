//! Physics models. All inputs and outputs are SI unless a name says otherwise. See docs/PHYSICS.md.
pub mod cryo;
pub mod emulate;
pub mod field;
pub mod line;
pub mod math;
pub mod modal;
pub mod pulse;
pub mod qubit;
pub mod system;

pub const H: f64 = 6.626_070_15e-34;
pub const HBAR: f64 = H / (2.0 * std::f64::consts::PI);
pub const E: f64 = 1.602_176_634e-19;
pub const KB: f64 = 1.380_649e-23;
pub const EPS0: f64 = 8.854_187_812_8e-12;
pub const MU0: f64 = 1.256_637_062_12e-6;
pub const PHI0: f64 = H / (2.0 * E);
pub const PI: f64 = std::f64::consts::PI;
