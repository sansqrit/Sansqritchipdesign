//! Ties layout, physics and checks together: analysis of a whole chip, templates, release packages, project storage.
pub mod analysis;
pub mod arrange;
pub mod catalogue;
pub mod circuit;
pub mod cpu;
pub mod devices;
pub mod emulator;
pub mod palace;
pub mod release;
pub mod store;
pub mod templates;

pub use analysis::{analyze, Analysis};