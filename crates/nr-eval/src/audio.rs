use crate::{Result, invalid, resample::Kernel};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
    io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}
impl Audio {
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels)
    }
    pub fn validate(&self) -> Result<()> {
        if self.sample_rate == 0
            || !(1..=2).contains(&self.channels)
            || !self
                .samples
                .len()
                .is_multiple_of(usize::from(self.channels))
            || self.samples.is_empty()
            || self.samples.iter().any(|x| !x.is_finite())
        {
            return Err(invalid("Expected finite, nonempty mono/stereo PCM").into());
        }
        Ok(())
    }
    pub fn frame(&self, index: usize) -> [f64; 2] {
        let n = index * usize::from(self.channels);
        let left = f64::from(self.samples[n]);
        [
            left,
            if self.channels == 1 {
                left
            } else {
                f64::from(self.samples[n + 1])
            },
        ]
    }
    pub fn to_rate(&self, rate: u32) -> Result<Self> {
        self.validate()?;
        if rate == 0 {
            return Err(invalid("Positive audio rate required").into());
        }
        if rate == self.sample_rate {
            return Ok(self.clone());
        }
        let kernel = Kernel::new(self.sample_rate, rate);
        let frames =
            (self.frames() as f64 * f64::from(rate) / f64::from(self.sample_rate)).round() as usize;
        if frames == 0 {
            return Err(invalid("Audio is shorter than one output sample").into());
        }
        let mut samples = Vec::with_capacity(frames * usize::from(self.channels));
        for n in 0..frames {
            let frame = kernel.audio(
                self,
                n as f64 * f64::from(self.sample_rate) / f64::from(rate),
            );
            samples.extend(
                frame[..usize::from(self.channels)]
                    .iter()
                    .map(|x| *x as f32),
            );
        }
        Ok(Self {
            samples,
            sample_rate: rate,
            channels: self.channels,
        })
    }
    pub fn pcm_bytes(&self) -> Vec<u8> {
        self.samples
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    }
}

pub fn read_audio(path: &Path) -> Result<Audio> {
    read(path, None)
}
pub fn write_wav(path: &Path, audio: &Audio) -> Result<()> {
    audio.validate()?;
    if audio.samples.len() as u64 > (u64::from(u32::MAX) - 128) / 4 {
        return Err(invalid("PCM exceeds the WAV RIFF size limit").into());
    }
    if audio
        .sample_rate
        .checked_mul(u32::from(audio.channels) * 4)
        .is_none()
    {
        return Err(invalid("Audio byte rate exceeds the WAV header limit").into());
    }
    if path.exists() {
        return Err(invalid("Output already exists").into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut buffer = BufWriter::with_capacity(65_536, file.as_file_mut());
        let mut writer = hound::WavWriter::new(
            &mut buffer,
            hound::WavSpec {
                channels: audio.channels,
                sample_rate: audio.sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for sample in &audio.samples {
            writer.write_sample(*sample)?;
        }
        writer.finalize()?;
        buffer.flush()?;
    }
    file.as_file().sync_all()?;
    file.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}
pub fn read_interval(path: &Path, start: f64, duration: f64) -> Result<Audio> {
    if !start.is_finite() || start < 0.0 || !duration.is_finite() || duration <= 0.0 {
        return Err(invalid("Invalid audio interval").into());
    }
    read(path, Some((start, duration)))
}
fn read(path: &Path, interval: Option<(f64, f64)>) -> Result<Audio> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !["wav", "flac"].contains(&extension.as_str()) {
        return Err(invalid("Input must be WAV or FLAC").into());
    }
    let stream = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(&extension);
    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|error| invalid(format!("Audio format probe: {error}")))?
        .format;
    let track = format
        .default_track()
        .ok_or_else(|| invalid("No audio track"))?;
    let id = track.id;
    let rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| invalid("Missing audio rate"))?;
    let channels = track
        .codec_params
        .channels
        .ok_or_else(|| invalid("Missing channels"))?
        .count();
    let declared_frames = track.codec_params.n_frames;
    if !(1..=2).contains(&channels) {
        return Err(invalid("Only mono/stereo audio is supported").into());
    }
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let (first, last) = interval.map_or((0, usize::MAX), |(start, duration)| {
        (
            (start * f64::from(rate)).round() as usize,
            ((start + duration) * f64::from(rate)).round() as usize,
        )
    });
    let mut position = 0;
    let mut samples = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(error) => {
                return Err(
                    invalid(format!("Audio packet after {position} frames: {error}")).into(),
                );
            }
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = decoder
            .decode(&packet)
            .map_err(|error| invalid(format!("Audio decode after {position} frames: {error}")))?;
        if audio.spec().rate != rate || audio.spec().channels.count() != channels {
            return Err(invalid("Audio format changed within input").into());
        }
        let count = audio.frames();
        let mut buffer = SampleBuffer::<f32>::new(audio.capacity() as u64, *audio.spec());
        buffer.copy_interleaved_ref(audio);
        let from = first.saturating_sub(position).min(count);
        let to = last.saturating_sub(position).min(count);
        if from < to {
            samples.extend_from_slice(&buffer.samples()[from * channels..to * channels]);
        }
        position += count;
        if position >= last {
            break;
        }
    }
    if interval.is_some() && position < last {
        return Err(invalid("Input is shorter than the requested interval").into());
    }
    if interval.is_none() && declared_frames.is_some_and(|count| (position as u64) < count) {
        return Err(invalid("Audio ended before its declared frame count").into());
    }
    let audio = Audio {
        samples,
        sample_rate: rate,
        channels: channels as u16,
    };
    audio.validate()?;
    Ok(audio)
}
