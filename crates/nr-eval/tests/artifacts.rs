#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::Audio,
    config::{Channels, GenerateOptions, Modulation},
    evaluate::{EvaluateOptions, evaluate_audio},
    generate::generate_audio,
};

#[test]
fn unwanted_side_noise_is_not_reported_as_wanted_stereo() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mono-program.sigmf");
    let mut source = support::source(0.25);
    for pair in source.samples.chunks_exact_mut(2) {
        pair[1] = pair[0];
    }
    let options = GenerateOptions {
        duration_seconds: 0.25,
        padding_seconds: 0.3,
        iq_rate: 1_024_000,
        ..GenerateOptions::default()
    };
    generate_audio(&source, &path, &options).unwrap();
    let mut archive = EvaluationArchive::open(&path).unwrap();
    let baseline = archive.audio("baseline").unwrap();
    let mut processed = baseline.clone();
    for (n, pair) in processed.samples.chunks_exact_mut(2).enumerate() {
        let noise = (std::f64::consts::TAU * 7349.0 * n as f64 / 48000.0).sin() as f32 * 0.04;
        pair[0] += noise;
        pair[1] -= noise;
    }
    let report = evaluate_audio(
        &mut archive,
        &processed,
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    assert_eq!(report.reference_component_present, [true, false]);
    assert!(report.processed.measures.side.gain.value.is_none());
    assert!(report.processed.measures.side.output_rms > 0.02);
    assert_eq!(report.processed.channel_structure, "two-channel");
}
#[test]
fn sparse_tonal_bursts_raise_quiet_artifact_and_tail_measurements() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("artifact-control.sigmf");
    let source = support::source(0.4);
    let options = GenerateOptions {
        duration_seconds: 0.4,
        padding_seconds: 0.5,
        iq_rate: 1_024_000,
        channels: Channels::Mono,
        ..GenerateOptions::for_mode(Modulation::Wfm)
    };
    generate_audio(&source, &path, &options).unwrap();
    let mut archive = EvaluationArchive::open(&path).unwrap();
    let mut processed = archive.audio("baseline").unwrap();
    for (n, value) in processed.samples.iter_mut().enumerate() {
        let t = n as f64 / 48000.0;
        if !(0.5..=0.9).contains(&t) && t.rem_euclid(0.08) < 0.008 {
            let frequency = 1000.0 + ((t / 0.08).floor() as usize % 5) as f64 * 400.0;
            *value += (0.2 * (std::f64::consts::TAU * frequency * t).sin()) as f32;
        }
    }
    let report = evaluate_audio(
        &mut archive,
        &processed,
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    let mid = &report.artifacts.mid;
    assert!(mid.processed_rms.value.unwrap() > mid.baseline_rms.value.unwrap() * 2.0);
    assert!(mid.processed_power_cv.value.unwrap() > mid.baseline_power_cv.value.unwrap() * 1.5);
    assert!(
        mid.kurtosis_ratio.value.unwrap() > 1.1,
        "{:?}",
        mid.kurtosis_ratio
    );
    assert!(
        report.artifacts.processed_tail_rms[0].value.unwrap()
            > report.artifacts.baseline_tail_rms[0].value.unwrap() * 2.0
    );
    assert!(!mid.processed_psd.is_empty());
}
#[test]
fn audio_rate_conversion_preserves_a_stereo_program() {
    let audio = support::source(0.3);
    let converted = audio.to_rate(44_100).unwrap().to_rate(48_000).unwrap();
    assert_eq!(converted.channels, 2);
    assert_eq!(converted.frames(), audio.frames());
    let a = Audio {
        samples: audio.samples[200..audio.samples.len() - 200].to_vec(),
        ..audio
    };
    let b = Audio {
        samples: converted.samples[200..converted.samples.len() - 200].to_vec(),
        ..converted
    };
    let error = a
        .samples
        .iter()
        .zip(&b.samples)
        .map(|(x, y)| f64::from(x - y).powi(2))
        .sum::<f64>()
        / a.samples.len() as f64;
    assert!(error.sqrt() < 0.00003);
}

#[test]
fn missing_processed_padding_is_unavailable_instead_of_synthetic_quiet_audio() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("trimmed.sigmf");
    let options = GenerateOptions {
        duration_seconds: 0.2,
        padding_seconds: 0.5,
        channels: Channels::Mono,
        iq_rate: 1_024_000,
        ..GenerateOptions::default()
    };
    generate_audio(&support::source(0.2), &path, &options).unwrap();
    let mut archive = EvaluationArchive::open(&path).unwrap();
    let baseline = archive.audio("baseline").unwrap();
    let processed = Audio {
        samples: baseline.samples[24_000..33_600].to_vec(),
        ..baseline
    };
    let report = evaluate_audio(
        &mut archive,
        &processed,
        &EvaluateOptions {
            delay_ms: Some(-500.0),
        },
    )
    .unwrap();
    assert_eq!(report.artifacts.quiet_frames, 0);
    assert!(report.artifacts.mid.processed_rms.value.is_none());
    assert!(report.artifacts.mid.processed_kurtosis.value.is_none());
    assert!(
        report
            .artifacts
            .processed_tail_rms
            .iter()
            .all(|m| m.value.is_none())
    );
    assert!(report.mid_sdr_improvement_db.value.unwrap().abs() < 1e-10);
}
