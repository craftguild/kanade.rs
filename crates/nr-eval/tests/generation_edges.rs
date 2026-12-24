#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::Audio,
    config::{Channels, GenerateOptions, Modulation},
    evaluate::{EvaluateOptions, evaluate_audio},
    generate::generate_audio,
    noise::{NoiseMode, Variation},
};

#[test]
fn zero_padding_has_no_quiet_score_and_time_snr_groups_cover_every_active_sample() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("no-padding.sigmf");
    let mut options = GenerateOptions {
        duration_seconds: 0.53,
        padding_seconds: 0.0,
        channels: Channels::Mono,
        iq_rate: 1_024_000,
        ..GenerateOptions::default()
    };
    options.noise.mode = NoiseMode::Range;
    options.noise.range_db = [-5.0, 15.0];
    options.noise.interval_seconds = 0.025;
    options.noise.variation = Variation::Step;
    generate_audio(&support::source(0.53), &path, &options).unwrap();
    let mut archive = EvaluationArchive::open(&path).unwrap();
    let baseline = archive.audio("baseline").unwrap();
    let report = evaluate_audio(
        &mut archive,
        &baseline,
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    let active_frames = (0.53 * 48_000.0_f64).round() as usize;
    let covered = active_frames.min(baseline.frames());
    assert_eq!(
        report.rf_snr_bands.iter().map(|b| b.frames).sum::<usize>(),
        covered
    );
    assert_eq!(report.time_windows.len(), 2);
    assert!(
        (report
            .time_windows
            .iter()
            .map(|w| w.duration_seconds)
            .sum::<f64>()
            * 48_000.0
            - covered as f64)
            .abs()
            < 1e-8
    );
    assert!(
        report
            .rf_snr_bands
            .iter()
            .all(|b| b.low_db >= -5.0 && b.high_db <= 15.0)
    );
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
}

#[test]
fn silent_carrier_modes_remain_evaluable_and_carrierless_silence_fails_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let source = Audio {
        samples: vec![0.0; 1920],
        sample_rate: 48_000,
        channels: 1,
    };
    for mode in [
        Modulation::Wfm,
        Modulation::Nfm,
        Modulation::Am,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ] {
        let path = dir.path().join(format!("{mode:?}.sigmf"));
        let options = GenerateOptions {
            duration_seconds: 0.04,
            padding_seconds: 0.02,
            iq_rate: 1_024_000,
            ..GenerateOptions::for_mode(mode)
        };
        let result = generate_audio(&source, &path, &options);
        if matches!(mode, Modulation::Dsb | Modulation::Usb | Modulation::Lsb) {
            assert!(result.is_err(), "{mode:?}");
            assert!(!path.exists());
        } else {
            result.unwrap();
            let mut archive = EvaluationArchive::open(&path).unwrap();
            let baseline = archive.audio("baseline").unwrap();
            let report =
                evaluate_audio(&mut archive, &baseline, &EvaluateOptions::default()).unwrap();
            assert_eq!(report.reference_component_present, [false, false]);
            assert!(report.processed.measures.mid.gain.value.is_none());
            assert!(report.processed.alignment.method.contains("unidentifiable"));
            assert!(serde_json::to_string(&report).is_ok());
        }
    }
    assert_eq!(
        std::fs::read_dir(dir.path()).unwrap().count(),
        3,
        "failed generation must remove temporary archives"
    );
}

#[test]
fn short_source_and_invalid_output_parent_leave_no_partial_archive() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.04);
    let output = dir.path().join("short.sigmf");
    assert!(generate_audio(&source, &output, &GenerateOptions::default()).is_err());
    let output = dir.path().join("missing/output.sigmf");
    assert!(
        generate_audio(
            &source,
            &output,
            &GenerateOptions {
                duration_seconds: 0.04,
                ..GenerateOptions::default()
            }
        )
        .is_err()
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
