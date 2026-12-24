//! Shared bounded spectral transport, reconstruction and raw observations.
//! STFT uses square-root Hann analysis/synthesis and 75% overlap; with four
//! overlapping windows, the squared-window sum is two. Method stages own NR.
#![forbid(unsafe_code)]
mod gain;
mod multiplex;
mod pilot;
mod rf;
mod stft;

pub use gain::GainApplication;
pub use multiplex::MultiplexFilter;
pub use pilot::{PilotStage, PilotTracker};
pub use rf::RfObserver;
pub use stft::{Band, Stft};
