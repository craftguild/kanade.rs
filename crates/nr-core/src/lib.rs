//! Original-I/Q-aware contracts for independently composable NR methods.
#![forbid(unsafe_code)]

mod audio;
mod fm_phase;
mod frame;
mod observations;
mod pipeline;

pub use audio::*;
pub use fm_phase::stereo_carriers;
pub use frame::*;
pub use observations::*;
pub use pipeline::*;

/// Division guard, never a physical noise estimate.
pub const EPSILON: f32 = 1e-12;

/// Convert a physical time constant to an update weight at a given hop.
pub fn smoothing(rate: f32, hop: usize, seconds: f32) -> f32 {
    -(-(hop as f32) / (rate * seconds)).exp_m1()
}
