//! SigMF 1.2.6 tar recordings with real PCM references and evaluation metadata.
//! https://sigmf.org/index.html#sigmf-file-types
use crate::{Result, config::GenerateOptions, noise::NoiseSchedule};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{fs::File, io::Read, path::Path};
pub(crate) const MANIFEST_LIMIT: usize = 16_777_216;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recording {
    pub role: String,
    pub name: String,
    pub datatype: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: u64,
    pub bytes: u64,
    pub sha512: String,
    pub metadata_sha512: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RfWindow {
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub target_snr_db: f64,
    pub realized_snr_db_prequant: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Quantization {
    pub clipped_components: u64,
    pub squared_error: f64,
    pub components: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub generator_version: String,
    pub source_sha512: String,
    pub options: GenerateOptions,
    pub source_channels: u16,
    pub channels: u16,
    pub active_seconds: [f64; 2],
    pub audio_gain: f64,
    pub iq_gain: f64,
    pub rf_signal_power: f64,
    pub carrier_offset_hz: f32,
    pub schedule: NoiseSchedule,
    pub rf_windows: Vec<RfWindow>,
    pub quantization: Quantization,
    pub recordings: Vec<Recording>,
    #[serde(default)]
    pub propagation: Option<crate::propagation::metadata::PropagationMetadata>,
    #[serde(default)]
    pub stereo: Option<crate::stereo::StereoSchedule>,
}
pub fn hash_reader(mut reader: impl Read) -> Result<String> {
    let mut hash = Sha512::new();
    let mut buffer = [0u8; 65_536];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn hash_file(path: &Path) -> Result<String> {
    hash_reader(File::open(path)?)
}

mod read;
mod write;
pub use read::EvaluationArchive;
pub(crate) use write::Writer;
