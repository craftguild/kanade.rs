#[path = "support/archive.rs"]
mod archive_support;
#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::read_audio,
    config::{Channels, GenerateOptions, Modulation, Pilot},
    generate::{generate_audio, generate_wav},
    noise::Variation,
    propagation::Reflection,
    stereo::{StereoImpairmentOptions, StereoSchedule},
};
use std::io::Read;

#[test]
fn schedules_cover_boundaries_and_are_independent_and_repeatable() {
    let config = StereoImpairmentOptions {
        side_gain: [0.0, 1.0],
        pilot_gain: [0.0, 1.0],
        interval_seconds: 0.5,
        ..Default::default()
    };
    let a = StereoSchedule::new(config.clone(), 2.0, 0).unwrap();
    let b = StereoSchedule::new(config.clone(), 2.0, 0).unwrap();
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
    assert_ne!(a.side[0].gain, a.pilot[0].gain);
    assert_eq!(a.gains_at(-1.0), a.gains_at(0.0));
    assert_eq!(a.gains_at(3.0), a.gains_at(2.0));
    for n in 0..=200 {
        assert!(
            a.gains_at(n as f64 / 100.0)
                .iter()
                .all(|v| (0.0..=1.0).contains(v))
        );
    }
    let mut changed = config.clone();
    changed.side_gain = [0.5; 2];
    let c = StereoSchedule::new(changed, 2.0, 0).unwrap();
    assert_eq!(
        serde_json::to_value(a.pilot).unwrap(),
        serde_json::to_value(c.pilot).unwrap()
    );
    let mut step = StereoSchedule::new(config, 2.0, 0).unwrap();
    step.config.variation = Variation::Step;
    assert_eq!(step.gains_at(0.499)[0], step.side[0].gain);
    assert_eq!(step.gains_at(0.5)[0], step.side[1].gain);
    for gain in [0.0, 0.5, 1.0] {
        let fixed = StereoSchedule::new(
            StereoImpairmentOptions {
                side_gain: [gain; 2],
                pilot_gain: [gain; 2],
                ..Default::default()
            },
            2.0,
            1,
        )
        .unwrap();
        assert_eq!(fixed.gains_at(1.3), [gain; 2]);
    }
}
#[test]
fn invalid_gains_and_unusable_modes_fail_before_publication() {
    for range in [
        [-0.1, 0.5],
        [0.0, 1.1],
        [0.5, 0.4],
        [f64::NAN, 0.5],
        [0.0, f64::INFINITY],
    ] {
        assert!(
            StereoSchedule::new(
                StereoImpairmentOptions {
                    side_gain: range,
                    ..Default::default()
                },
                1.0,
                1
            )
            .is_err()
        );
    }
    for interval in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-20] {
        assert!(
            StereoSchedule::new(
                StereoImpairmentOptions {
                    interval_seconds: interval,
                    ..Default::default()
                },
                1.0,
                1
            )
            .is_err()
        );
    }
    let dir = tempfile::tempdir().unwrap();
    for (n, mode) in [
        Modulation::Nfm,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ]
    .into_iter()
    .enumerate()
    {
        let output = dir.path().join(format!("{n}.sigmf"));
        let options = GenerateOptions {
            stereo_impairment: Some(Default::default()),
            duration_seconds: 0.02,
            ..GenerateOptions::for_mode(mode)
        };
        assert!(generate_audio(&support::source(0.02), &output, &options).is_err());
        assert!(!output.exists());
    }
    let mut options = GenerateOptions {
        stereo_impairment: Some(Default::default()),
        ..Default::default()
    };
    options.channels = Channels::Mono;
    assert!(options.validate().is_err());
    options.channels = Channels::Stereo;
    options.pilot = Pilot::Off;
    assert!(options.validate().is_err());
    options.pilot = Pilot::On;
    options.channels = Channels::Auto;
    assert!(options.resolved_channels(1).is_err());
}
#[test]
fn iq_and_wav_include_impairments_but_original_and_clean_remain_unimpaired() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.15);
    let input = dir.path().join("source.flac");
    support::flac(&input, &source);
    let source = read_audio(&input).unwrap();
    for mode in [Modulation::Wfm, Modulation::Am] {
        let mut options = GenerateOptions {
            duration_seconds: 0.15,
            padding_seconds: 0.6,
            iq_rate: 1_024_000,
            channels: Channels::Stereo,
            ..GenerateOptions::for_mode(mode)
        };
        options.noise.snr_db = 50.0;
        let plain = dir.path().join(format!("{mode:?}-plain.sigmf"));
        generate_audio(&source, &plain, &options).unwrap();
        let mut reference = EvaluationArchive::open(&plain).unwrap();
        options.stereo_impairment = Some(StereoImpairmentOptions {
            side_gain: [0.0; 2],
            ..Default::default()
        });
        let impaired = dir.path().join(format!("{mode:?}-impaired.sigmf"));
        generate_audio(&source, &impaired, &options).unwrap();
        let mut actual = EvaluationArchive::open(&impaired).unwrap();
        assert_eq!(
            actual.audio("original").unwrap().samples,
            reference.audio("original").unwrap().samples
        );
        let clean = actual.audio("clean").unwrap();
        let baseline = actual.audio("baseline").unwrap();
        let side = |audio: &kanade_nr_eval::audio::Audio| {
            audio
                .samples
                .chunks_exact(2)
                .map(|s| f64::from(s[0] - s[1]).powi(2))
                .sum::<f64>()
        };
        assert!(
            side(&baseline) < side(&clean) * 0.01,
            "{mode:?}: side was not suppressed"
        );
        let clean_reference = reference.audio("clean").unwrap();
        let error: f64 = clean
            .samples
            .iter()
            .zip(&clean_reference.samples)
            .map(|(a, b)| f64::from(a - b).powi(2))
            .sum();
        assert!(error < 0.01, "{mode:?}: clean error {error}");
        let wav = impaired.with_extension("wav");
        generate_wav(&input, &wav, &options).unwrap();
        assert_eq!(read_audio(&wav).unwrap().samples, baseline.samples);
        let mut iq = Vec::new();
        actual.reader("iq").unwrap().read_to_end(&mut iq).unwrap();
        let mut receiver = kanade_dsp::Receiver::new(options.receiver(2)).unwrap();
        assert_eq!(receiver.process(&iq).unwrap(), baseline.samples);
        assert!(actual.manifest.stereo.is_some());
        let schedule = actual.manifest.stereo.as_ref().unwrap();
        assert_eq!(schedule.duration_seconds, 1.35);
        options.stereo_impairment = Some(StereoImpairmentOptions {
            side_gain: [0.2, 0.8],
            pilot_gain: [0.02, 1.0],
            interval_seconds: 0.15,
            ..Default::default()
        });
        options.propagation.reflection = Some(Reflection::default());
        let combined = dir.path().join(format!("{mode:?}-combined.sigmf"));
        generate_audio(&source, &combined, &options).unwrap();
        EvaluationArchive::open(&combined).unwrap();
    }
}
#[test]
fn tampered_or_missing_schedules_are_rejected_and_v2_is_readable() {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.sigmf");
    let mut options = GenerateOptions {
        duration_seconds: 0.04,
        padding_seconds: 0.05,
        iq_rate: 1_024_000,
        ..Default::default()
    };
    generate_audio(&support::source(0.04), &plain, &options).unwrap();
    let legacy = dir.path().join("v2.sigmf");
    archive_support::rewrite_manifest(&plain, &legacy, |value| {
        value["schema_version"] = 2.into();
        value.as_object_mut().unwrap().remove("stereo");
        value["options"]
            .as_object_mut()
            .unwrap()
            .remove("stereo_impairment");
    });
    EvaluationArchive::open(&legacy).unwrap();
    options.stereo_impairment = Some(StereoImpairmentOptions {
        side_gain: [0.2, 0.8],
        ..Default::default()
    });
    let original = dir.path().join("stereo.sigmf");
    generate_audio(&support::source(0.04), &original, &options).unwrap();
    for n in 0..3 {
        let bad = dir.path().join(format!("bad{n}.sigmf"));
        archive_support::rewrite_manifest(&original, &bad, |value| match n {
            0 => {
                value["stereo"]["side"][0]["gain"] = 0.123.into();
            }
            1 => {
                value.as_object_mut().unwrap().remove("stereo");
            }
            _ => {
                value["schema_version"] = 2.into();
            }
        });
        assert!(EvaluationArchive::open(&bad).is_err());
    }
}

#[test]
fn half_difference_gain_is_measured_against_the_unimpaired_stereo_target() {
    use kanade_nr_eval::evaluate::{EvaluateOptions, evaluate_audio};
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.3);
    for mode in [Modulation::Wfm, Modulation::Am] {
        let options = GenerateOptions {
            duration_seconds: 0.3,
            padding_seconds: 0.7,
            iq_rate: 1_024_000,
            channels: Channels::Stereo,
            stereo_impairment: Some(StereoImpairmentOptions {
                side_gain: [0.5; 2],
                ..Default::default()
            }),
            noise: kanade_nr_eval::noise::NoiseConfig {
                snr_db: 50.0,
                ..Default::default()
            },
            ..GenerateOptions::for_mode(mode)
        };
        let path = dir.path().join(format!("{mode:?}.sigmf"));
        generate_audio(&source, &path, &options).unwrap();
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
        let relative = report.baseline.relative_side_gain.value.unwrap();
        assert!((relative - 0.5).abs() < 0.05, "{mode:?}: {relative}");
        assert!(report.baseline.side.reference_error_rms > 0.01);
        assert!(report.stereo.is_some());
    }
}

#[test]
fn schedule_duration_uses_rounded_rf_frames_for_fractional_audio_intervals() {
    let dir = tempfile::tempdir().unwrap();
    for (n, duration) in [0.001, 0.0011, 0.0013].into_iter().enumerate() {
        let options = GenerateOptions {
            duration_seconds: duration,
            padding_seconds: 0.0001,
            iq_rate: 1_024_000,
            stereo_impairment: Some(Default::default()),
            ..Default::default()
        };
        let path = dir.path().join(format!("{n}.sigmf"));
        generate_audio(&support::source(0.01), &path, &options).unwrap();
        EvaluationArchive::open(&path).unwrap();
    }
}
