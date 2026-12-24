//! Reference-based receiver NR measurements and reproducible synthetic I/Q.
#![forbid(unsafe_code)]
mod alignment;
pub mod archive;
mod artifacts;
pub mod audio;
pub mod config;
pub mod evaluate;
pub mod generate;
mod metrics;
pub mod noise;
pub mod propagation;
mod resample;
mod spectra;
pub mod stereo;
mod waveform;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) fn invalid(message: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into())
}
