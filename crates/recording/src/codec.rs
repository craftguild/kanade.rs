use crate::{Encoding, Error, RecordingFormat, Result};
use std::{
    fs::{File, OpenOptions},
    io::BufWriter,
    path::Path,
};
mod flac;
pub mod iq;
mod mp3;

pub enum Writer {
    Wav(Box<hound::WavWriter<BufWriter<File>>>),
    Flac(Box<flac::Flac>),
    Mp3(Box<mp3::Mp3>),
    Iq(Box<iq::Iq>),
}
impl Writer {
    pub fn open(path: &Path, settings: &Encoding) -> Result<Self> {
        settings.validate()?;
        match settings.format {
            RecordingFormat::Wav => {
                let file = OpenOptions::new().write(true).create_new(true).open(path)?;
                let wav = hound::WavWriter::new(
                    BufWriter::new(file),
                    hound::WavSpec {
                        channels: 2,
                        sample_rate: 48_000,
                        bits_per_sample: 16,
                        sample_format: hound::SampleFormat::Int,
                    },
                )
                .map_err(error)?;
                Ok(Self::Wav(Box::new(wav)))
            }
            RecordingFormat::Flac => Ok(Self::Flac(Box::new(flac::Flac::open(
                path,
                settings.compression,
            )?))),
            RecordingFormat::Mp3 => Ok(Self::Mp3(Box::new(mp3::Mp3::open(path, settings)?))),
            RecordingFormat::Iq => Err(Error("I/Q recording requires capture metadata".into())),
        }
    }
    pub fn write(&mut self, pcm: &[f32]) -> Result<()> {
        if !pcm.len().is_multiple_of(2) {
            return Err(Error("Stereo PCM requires complete L/R frames".into()));
        }
        let samples: Vec<i16> = pcm
            .iter()
            .map(|s| (s.clamp(-1., 1.) * 32767.).round() as i16)
            .collect();
        match self {
            Self::Wav(w) => {
                for sample in samples {
                    w.write_sample(sample).map_err(error)?;
                }
                Ok(())
            }
            Self::Flac(f) => f.write(&samples),
            Self::Mp3(m) => m.write(&samples),
            Self::Iq(_) => Err(Error(
                "An I/Q recording requires raw receiver samples".into(),
            )),
        }
    }
    pub fn write_iq(&mut self, samples: &[u8]) -> Result<()> {
        match self {
            Self::Iq(writer) => writer.write(samples),
            _ => Err(Error("An audio recording requires decoded PCM".into())),
        }
    }
    pub fn finish(self) -> Result<()> {
        match self {
            Self::Wav(w) => w.finalize().map_err(error),
            Self::Flac(f) => f.finish(),
            Self::Mp3(m) => m.finish(),
            Self::Iq(iq) => iq.finish(),
        }
    }
}
fn error(e: impl std::fmt::Debug) -> Error {
    Error(format!("Audio encoder: {e:?}"))
}
