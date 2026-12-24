use crate::{
    Result,
    archive::{Manifest, Quantization, Writer, hash_file, hash_reader},
    audio::{Audio, read_interval, write_wav},
    config::{AUDIO_RATE, GenerateOptions},
    invalid, waveform,
};
use std::{io::Seek, path::Path};
mod render;

/// Generation phases and completed I/Q frames, independent of terminal output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Decoding,
    Preparing,
    Rendering { completed: u64, total: u64 },
    Writing,
}

pub struct Audition {
    pub frames: usize,
    pub sample_rate: u32,
    pub channels: u16,
    pub quantization: Quantization,
    pub propagation: crate::propagation::metadata::PropagationMetadata,
    pub stereo: Option<crate::stereo::StereoSchedule>,
}

/// Render the generated noisy I/Q through the NR OFF receiver into a listening WAV.
pub fn generate_wav(input: &Path, output: &Path, options: &GenerateOptions) -> Result<Audition> {
    generate_wav_with_progress(input, output, options, |_| {})
}

pub fn generate_wav_with_progress(
    input: &Path,
    output: &Path,
    options: &GenerateOptions,
    mut progress: impl FnMut(Progress),
) -> Result<Audition> {
    options.validate()?;
    if output.exists() {
        return Err(invalid("Output already exists").into());
    }
    progress(Progress::Decoding);
    let selected = read_interval(input, options.start_seconds, options.duration_seconds)?;
    progress(Progress::Preparing);
    let waveform = waveform::prepare(&selected, options)?;
    let rendered = render::render(&waveform, options, None, &mut progress)?;
    progress(Progress::Writing);
    write_wav(output, &rendered.noisy)?;
    Ok(Audition {
        frames: rendered.noisy.frames(),
        sample_rate: rendered.noisy.sample_rate,
        channels: rendered.noisy.channels,
        quantization: rendered.quantization,
        propagation: waveform.propagation,
        stereo: waveform.stereo,
    })
}

pub fn generate(input: &Path, output: &Path, options: &GenerateOptions) -> Result<Manifest> {
    generate_with_progress(input, output, options, |_| {})
}

pub fn generate_with_progress(
    input: &Path,
    output: &Path,
    options: &GenerateOptions,
    mut progress: impl FnMut(Progress),
) -> Result<Manifest> {
    options.validate()?;
    progress(Progress::Decoding);
    let source = read_interval(input, options.start_seconds, options.duration_seconds)?;
    generate_selected(&source, output, options, hash_file(input)?, &mut progress)
}
/// Generate from complete decoded input, selecting the interval in options.
pub fn generate_audio(
    source: &Audio,
    output: &Path,
    options: &GenerateOptions,
) -> Result<Manifest> {
    options.validate()?;
    let source = source.to_rate(AUDIO_RATE)?;
    let first = (options.start_seconds * f64::from(AUDIO_RATE)).round() as usize;
    let last = ((options.start_seconds + options.duration_seconds) * f64::from(AUDIO_RATE)).round()
        as usize;
    if last > source.frames() || first >= last {
        return Err(invalid("Input is shorter than the requested interval").into());
    }
    let hash = hash_reader(source.pcm_bytes().as_slice())?;
    let selected = Audio {
        samples: source.samples
            [first * usize::from(source.channels)..last * usize::from(source.channels)]
            .to_vec(),
        sample_rate: AUDIO_RATE,
        channels: source.channels,
    };
    generate_selected(&selected, output, options, hash, &mut |_| {})
}
fn generate_selected(
    source: &Audio,
    output: &Path,
    options: &GenerateOptions,
    source_sha512: String,
    progress: &mut dyn FnMut(Progress),
) -> Result<Manifest> {
    let mut archive = Writer::new(output, options.bandwidth_hz)?;
    progress(Progress::Preparing);
    let waveform = waveform::prepare(source, options)?;
    let mut iq_file = tempfile::tempfile()?;
    let rendered = render::render(&waveform, options, Some(&mut iq_file), progress)?;
    progress(Progress::Writing);
    iq_file.rewind()?;
    archive.recording(
        "iq",
        "capture",
        None,
        Some((&mut iq_file, options.iq_rate, rendered.frames)),
    )?;
    archive.recording("original", "original", Some(&waveform.original), None)?;
    archive.recording("clean", "reference", rendered.clean.as_ref(), None)?;
    archive.recording("baseline", "baseline", Some(&rendered.noisy), None)?;
    archive.finish(
        output,
        Manifest {
            schema_version: 3,
            generator_version: env!("CARGO_PKG_VERSION").into(),
            source_sha512,
            options: options.clone(),
            source_channels: source.channels,
            channels: waveform.channels,
            active_seconds: waveform.active_seconds,
            audio_gain: waveform.audio_gain,
            iq_gain: waveform.iq_gain,
            rf_signal_power: waveform.signal_power,
            carrier_offset_hz: crate::config::OFFSET_HZ,
            schedule: waveform.schedule,
            rf_windows: waveform.windows,
            quantization: rendered.quantization,
            recordings: Vec::new(),
            propagation: Some(waveform.propagation),
            stereo: waveform.stereo,
        },
    )
}
