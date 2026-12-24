#[path = "support/archive.rs"]
mod archive_support;
#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::read_audio,
    config::{GenerateOptions, Modulation},
    evaluate::{EvaluateOptions, evaluate_audio},
    generate::{generate_audio, generate_wav},
    propagation::{Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing},
};
use std::io::Read;

fn models() -> Vec<PropagationOptions> {
    vec![
        PropagationOptions::default(),
        PropagationOptions {
            reflection: Some(Reflection::default()),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction::default()),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering::default()),
            ..Default::default()
        },
        PropagationOptions {
            refraction: Some(Refraction::default()),
            ..Default::default()
        },
        PropagationOptions {
            shadowing: Some(Shadowing::default()),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection::default()),
            diffraction: Some(Diffraction::default()),
            scattering: Some(Scattering::default()),
            refraction: Some(Refraction::default()),
            shadowing: Some(Shadowing::default()),
        },
    ]
}
#[test]
fn all_modes_and_models_share_verified_iq_wav_and_clean_references() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.04);
    let input = dir.path().join("source.flac");
    support::flac(&input, &source);
    let decoded = read_audio(&input).unwrap();
    for mode in [
        Modulation::Wfm,
        Modulation::Nfm,
        Modulation::Am,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ] {
        for (index, propagation) in models().into_iter().enumerate() {
            let options = GenerateOptions {
                duration_seconds: 0.04,
                padding_seconds: 0.05,
                iq_rate: 1_024_000,
                propagation,
                ..GenerateOptions::for_mode(mode)
            };
            let path = dir.path().join(format!("{mode:?}-{index}.sigmf"));
            let wav = path.with_extension("wav");
            let manifest = generate_audio(&decoded, &path, &options).unwrap();
            let audition = generate_wav(&input, &wav, &options).unwrap();
            assert_eq!(manifest.schema_version, 3);
            assert_eq!(manifest.quantization.clipped_components, 0);
            assert_eq!(
                manifest.propagation.as_ref().unwrap().order,
                options.propagation.order()
            );
            assert_eq!(audition.propagation.order, options.propagation.order());
            let mut archive =
                EvaluationArchive::open(&path).unwrap_or_else(|e| panic!("{mode:?}/{index}: {e}"));
            let baseline = archive.audio("baseline").unwrap();
            assert_eq!(
                read_audio(&wav).unwrap().samples,
                baseline.samples,
                "{mode:?}/{index}"
            );
            let mut iq = Vec::new();
            archive.reader("iq").unwrap().read_to_end(&mut iq).unwrap();
            let mut receiver =
                kanade_dsp::Receiver::new(options.receiver(manifest.channels)).unwrap();
            let mut replay: Vec<_> = iq
                .chunks(32768)
                .flat_map(|c| receiver.process(c).unwrap())
                .collect();
            if manifest.channels == 1 {
                replay = replay.chunks_exact(2).map(|s| s[0]).collect();
            }
            assert_eq!(replay, baseline.samples, "{mode:?}/{index}");
            let report = evaluate_audio(
                &mut archive,
                &baseline,
                &EvaluateOptions {
                    delay_ms: Some(0.0),
                },
            )
            .unwrap();
            assert_eq!(report.mid_sdr_improvement_db.value, Some(0.0));
            assert_eq!(
                report.propagation.unwrap().order,
                options.propagation.order()
            );
        }
    }
}
#[test]
fn attenuation_keeps_noise_calibration_and_does_not_attenuate_the_clean_target() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.1);
    let base = GenerateOptions {
        duration_seconds: 0.1,
        padding_seconds: 0.1,
        iq_rate: 1_024_000,
        ..Default::default()
    };
    let off = dir.path().join("off.sigmf");
    let off_manifest = generate_audio(&source, &off, &base).unwrap();
    let shadow = dir.path().join("shadow.sigmf");
    let manifest = generate_audio(
        &source,
        &shadow,
        &GenerateOptions {
            propagation: PropagationOptions {
                shadowing: Some(Shadowing {
                    loss_db: 12.0,
                    variation_db: 0.0,
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..base
        },
    )
    .unwrap();
    assert_eq!(manifest.rf_signal_power, off_manifest.rf_signal_power);
    assert_eq!(
        serde_json::to_value(&manifest.rf_windows).unwrap(),
        serde_json::to_value(&off_manifest.rf_windows).unwrap()
    );
    for (a, b) in manifest
        .propagation
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .zip(&off_manifest.propagation.as_ref().unwrap().windows)
    {
        assert_eq!(a.noise_power, b.noise_power);
        assert!((a.snr_db_prequant.value.unwrap() - 8.0).abs() < 1.0);
    }
    let mut archive = EvaluationArchive::open(&shadow).unwrap();
    let clean = archive.audio("clean").unwrap();
    let mut reference = EvaluationArchive::open(&off).unwrap();
    let off_clean = reference.audio("clean").unwrap();
    let rms =
        |s: &[f32]| (s.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / s.len() as f64).sqrt();
    assert!((rms(&clean.samples) / rms(&off_clean.samples) - 1.0).abs() < 0.01);
}
#[test]
fn complete_cancellation_has_defined_metadata_and_keeps_the_original_stereo_target() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cancel.sigmf");
    let options = GenerateOptions {
        duration_seconds: 0.08,
        padding_seconds: 0.1,
        iq_rate: 1_024_000,
        propagation: PropagationOptions {
            reflection: Some(Reflection {
                delay_us: 0.0,
                level_db: 0.0,
                phase_deg: 180.0,
                doppler_hz: 0.0,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let manifest = generate_audio(&support::source(0.08), &path, &options).unwrap();
    assert!(
        manifest
            .propagation
            .as_ref()
            .unwrap()
            .windows
            .iter()
            .all(|w| w.snr_db_prequant.value.is_none() && w.snr_db_prequant.reason.is_some())
    );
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
    assert_eq!(report.reference_component_present, [true, true]);
    assert!(report.baseline.side.reference_rms > 0.001);
    assert!(serde_json::to_string(&report).is_ok());
}
#[test]
fn v1_archives_remain_readable_and_v2_metadata_is_validated() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("new.sigmf");
    generate_audio(
        &support::source(0.04),
        &source,
        &GenerateOptions {
            duration_seconds: 0.04,
            padding_seconds: 0.05,
            iq_rate: 1_024_000,
            ..Default::default()
        },
    )
    .unwrap();
    let old = dir.path().join("old.sigmf");
    archive_support::rewrite_manifest(&source, &old, |m| {
        m["schema_version"] = 1.into();
        m.as_object_mut().unwrap().remove("propagation");
        m["options"].as_object_mut().unwrap().remove("propagation");
    });
    let mut archive = EvaluationArchive::open(&old).unwrap();
    assert!(archive.manifest.options.propagation.is_disabled());
    let baseline = archive.audio("baseline").unwrap();
    assert!(
        evaluate_audio(
            &mut archive,
            &baseline,
            &EvaluateOptions {
                delay_ms: Some(0.0)
            }
        )
        .unwrap()
        .propagation
        .is_none()
    );
    for index in 0..5 {
        let path = dir.path().join(format!("invalid-{index}.sigmf"));
        archive_support::rewrite_manifest(&source, &path, |m| match index {
            0 => m["propagation"]["algorithm"] = "unknown".into(),
            1 => m["propagation"]["seed"] = 999.into(),
            2 => m["propagation"]["order"] = serde_json::json!(["shadowing"]),
            3 => m["propagation"]["windows"][0]["noise_power"] = (-1.0).into(),
            _ => {
                m.as_object_mut().unwrap().remove("propagation");
            }
        });
        assert!(EvaluationArchive::open(&path).is_err(), "{index}");
    }
}
