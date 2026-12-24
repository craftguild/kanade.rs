pub use crate::alignment::Alignment;
pub use crate::artifacts::{Artifacts, QuietComponent};
pub use crate::metrics::{Band, Component, Measurement as Metric, Measures};
use crate::{
    Result, alignment,
    archive::{EvaluationArchive, Quantization, RfWindow, hash_file},
    artifacts,
    audio::{Audio, read_audio},
    config::AUDIO_RATE,
    invalid,
    metrics::{self, CrossPower, Measurement, components},
    noise::NoiseSchedule,
};
use serde::Serialize;
use std::{collections::BTreeMap, ops::Range, path::Path};

#[derive(Clone, Debug, Default)]
pub struct EvaluateOptions {
    pub delay_ms: Option<f64>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Comparison {
    pub alignment: Alignment,
    pub output_channels: u16,
    pub channel_structure: String,
    pub measures: Measures,
    pub bands: Vec<Band>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Window {
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub target_rf_snr_db: f64,
    pub baseline: Measures,
    pub processed: Measures,
}
#[derive(Clone, Debug, Serialize)]
pub struct SnrBand {
    pub low_db: f64,
    pub high_db: f64,
    pub frames: usize,
    pub baseline: Measures,
    pub processed: Measures,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub evaluator_version: String,
    pub reference_sha512: String,
    pub processed_sha512: String,
    pub noise_schedule: NoiseSchedule,
    pub quantization: Quantization,
    pub active_seconds: [f64; 2],
    pub reference_component_present: [bool; 2],
    pub input_rf_windows: Vec<RfWindow>,
    pub propagation: Option<crate::propagation::metadata::PropagationMetadata>,
    pub stereo: Option<crate::stereo::StereoSchedule>,
    pub baseline: Measures,
    pub processed: Comparison,
    pub mid_sdr_improvement_db: Measurement,
    pub side_sdr_improvement_db: Measurement,
    pub mid_coherent_snr_improvement_db: Measurement,
    pub side_coherent_snr_improvement_db: Measurement,
    pub artifacts: Artifacts,
    pub time_windows: Vec<Window>,
    pub rf_snr_bands: Vec<SnrBand>,
}

/// Compare in-memory PCM without an NR implementation or device dependency.
pub fn compare_audio(
    reference: &Audio,
    processed: &Audio,
    active_seconds: [f64; 2],
    options: &EvaluateOptions,
) -> Result<Comparison> {
    reference.validate()?;
    processed.validate()?;
    let reference = reference.to_rate(AUDIO_RATE)?;
    let processed = processed.to_rate(AUDIO_RATE)?;
    let active = active_range(&reference, active_seconds)?;
    let (aligned, alignment) =
        alignment::align(&reference, &processed, active.clone(), options.delay_ms)?;
    Ok(comparison(&reference, &aligned, active, alignment))
}
pub fn evaluate(reference: &Path, processed: &Path, options: &EvaluateOptions) -> Result<Report> {
    let mut archive = EvaluationArchive::open(reference)?;
    let observed = read_audio(processed)?.to_rate(AUDIO_RATE)?;
    let mut report = evaluate_audio(&mut archive, &observed, options)?;
    report.reference_sha512 = hash_file(reference)?;
    report.processed_sha512 = hash_file(processed)?;
    Ok(report)
}
/// Evaluate externally processed PCM against an opened, verified SigMF.
pub fn evaluate_audio(
    archive: &mut EvaluationArchive,
    observed: &Audio,
    options: &EvaluateOptions,
) -> Result<Report> {
    let mut reference = archive.audio("clean")?;
    let original = archive.audio("original")?;
    let baseline_pcm = archive.audio("baseline")?;
    let observed = observed.to_rate(AUDIO_RATE)?;
    let manifest = &archive.manifest;
    let active = active_range(&reference, manifest.active_seconds)?;
    let mut original_power = [0.0; 2];
    for n in active.clone() {
        let values = components(original.frame(n));
        for (power, value) in original_power.iter_mut().zip(values) {
            *power += value.norm_sqr();
        }
    }
    let reference_component_present = original_power.map(|p| p > 1e-20);
    // Receiver quantization or pilot leakage cannot create wanted M/D content.
    if reference_component_present.iter().any(|present| !present) {
        for n in 0..reference.frames() {
            let mut values = components(reference.frame(n));
            for (value, present) in values.iter_mut().zip(reference_component_present) {
                if !present {
                    *value = Default::default();
                }
            }
            let index = n * usize::from(reference.channels);
            reference.samples[index] = (values[0].re + values[1].re) as f32;
            if reference.channels == 2 {
                reference.samples[index + 1] = (values[0].re - values[1].re) as f32;
            }
        }
    }
    if baseline_pcm.frames() != reference.frames() {
        return Err(invalid("Baseline/reference length mismatch").into());
    }
    let (processed_pcm, alignment) =
        alignment::align(&reference, &observed, active.clone(), options.delay_ms)?;
    let coverage = (-alignment.delay_samples)
        .ceil()
        .clamp(0.0, reference.frames() as f64) as usize
        ..(observed.frames() as f64 - alignment.delay_samples)
            .floor()
            .clamp(0.0, reference.frames() as f64) as usize;
    let processed = comparison(&reference, &processed_pcm, active.clone(), alignment);
    let baseline = metrics::measure(&reference, &baseline_pcm, active.clone());
    let improvement = |a: &Measurement, b: &Measurement| match (a.value, b.value) {
        (Some(x), Some(y)) => Measurement::value(x - y),
        _ => Measurement::na("one or both ratios are undefined"),
    };
    let artifacts = artifacts::measure(
        &reference,
        &baseline_pcm,
        &processed_pcm,
        manifest.active_seconds,
        coverage,
    );
    let mut time_windows = Vec::new();
    let mut groups: BTreeMap<i32, (usize, CrossPower, CrossPower)> = BTreeMap::new();
    let window = (AUDIO_RATE / 2) as usize;
    for start in (active.start..active.end).step_by(window) {
        let end = (start + window).min(active.end);
        let start_seconds = start as f64 / f64::from(AUDIO_RATE);
        let duration_seconds = (end - start) as f64 / f64::from(AUDIO_RATE);
        let target = manifest
            .schedule
            .snr_at(start_seconds + duration_seconds * 0.5 - manifest.active_seconds[0]);
        for n in start..end {
            let instantaneous = manifest
                .schedule
                .snr_at(n as f64 / f64::from(AUDIO_RATE) - manifest.active_seconds[0]);
            let group = groups
                .entry((instantaneous / 5.0).floor() as i32)
                .or_default();
            let x = components(reference.frame(n));
            group.1.push(x, components(baseline_pcm.frame(n)));
            group.2.push(x, components(processed_pcm.frame(n)));
            group.0 += 1;
        }
        time_windows.push(Window {
            start_seconds,
            duration_seconds,
            target_rf_snr_db: target,
            baseline: metrics::measure(&reference, &baseline_pcm, start..end),
            processed: metrics::measure(&reference, &processed_pcm, start..end),
        });
    }
    let rf_snr_bands = groups
        .into_iter()
        .map(|(band, (frames, a, b))| SnrBand {
            low_db: f64::from(band) * 5.0,
            high_db: f64::from(band + 1) * 5.0,
            frames,
            baseline: a.measures(frames as f64),
            processed: b.measures(frames as f64),
        })
        .collect();
    Ok(Report {
        schema_version: 3,
        evaluator_version: env!("CARGO_PKG_VERSION").into(),
        reference_sha512: String::new(),
        processed_sha512: String::new(),
        noise_schedule: manifest.schedule.clone(),
        quantization: manifest.quantization.clone(),
        active_seconds: manifest.active_seconds,
        reference_component_present,
        input_rf_windows: manifest.rf_windows.clone(),
        propagation: manifest.propagation.clone(),
        stereo: manifest.stereo.clone(),
        mid_sdr_improvement_db: improvement(
            &processed.measures.mid.reference_sdr_db,
            &baseline.mid.reference_sdr_db,
        ),
        side_sdr_improvement_db: improvement(
            &processed.measures.side.reference_sdr_db,
            &baseline.side.reference_sdr_db,
        ),
        mid_coherent_snr_improvement_db: improvement(
            &processed.measures.mid.coherent_signal_residual_db,
            &baseline.mid.coherent_signal_residual_db,
        ),
        side_coherent_snr_improvement_db: improvement(
            &processed.measures.side.coherent_signal_residual_db,
            &baseline.side.coherent_signal_residual_db,
        ),
        baseline,
        processed,
        artifacts,
        time_windows,
        rf_snr_bands,
    })
}
fn active_range(audio: &Audio, seconds: [f64; 2]) -> Result<Range<usize>> {
    if seconds.iter().any(|x| !x.is_finite()) || seconds[0] < 0.0 || seconds[1] <= seconds[0] {
        return Err(invalid("Invalid active interval").into());
    }
    let first = (seconds[0] * f64::from(audio.sample_rate)).round() as usize;
    let last = (seconds[1] * f64::from(audio.sample_rate)).round() as usize;
    if first >= last.min(audio.frames()) || last > audio.frames() + 1 {
        return Err(invalid("Active interval exceeds reference PCM").into());
    }
    Ok(first..last.min(audio.frames()))
}
fn comparison(
    reference: &Audio,
    observed: &Audio,
    active: Range<usize>,
    alignment: Alignment,
) -> Comparison {
    let channel_structure = if observed.channels == 1 {
        "mono"
    } else if active.clone().all(|n| {
        let f = observed.frame(n);
        f[0] == f[1]
    }) {
        "dual-mono"
    } else {
        "two-channel"
    };
    Comparison {
        alignment,
        output_channels: observed.channels,
        channel_structure: channel_structure.into(),
        measures: metrics::measure(reference, observed, active.clone()),
        bands: metrics::bands(reference, observed, active),
    }
}
