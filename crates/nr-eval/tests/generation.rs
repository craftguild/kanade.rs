#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::read_audio,
    config::{Channels, GenerateOptions, Modulation, MonoSource},
    evaluate::{EvaluateOptions, evaluate_audio},
    generate::{generate, generate_audio},
    noise::{NoiseMode, Variation},
};
use std::io::{Read, Seek, SeekFrom, Write};

fn options(mode: Modulation) -> GenerateOptions {
    GenerateOptions {
        duration_seconds: 0.18,
        padding_seconds: 0.2,
        iq_rate: 1_024_000,
        ..GenerateOptions::for_mode(mode)
    }
}
#[test]
fn six_modulators_emit_verified_sigmf_and_replay_the_recorded_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.18);
    for mode in [
        Modulation::Wfm,
        Modulation::Nfm,
        Modulation::Am,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ] {
        let path = dir.path().join(format!("{mode:?}.sigmf"));
        let options = options(mode);
        let manifest = generate_audio(&source, &path, &options).unwrap();
        assert_eq!(manifest.quantization.clipped_components, 0, "{mode:?}");
        assert!(
            manifest
                .rf_windows
                .iter()
                .all(|w| (w.realized_snr_db_prequant - 20.0).abs() < 1.5),
            "{mode:?}: {:?}",
            manifest.rf_windows
        );
        let mut archive = EvaluationArchive::open(&path).unwrap();
        let reference = archive.audio("clean").unwrap();
        let baseline = archive.audio("baseline").unwrap();
        assert!(
            reference.samples.iter().map(|x| x * x).sum::<f32>() > 1.0,
            "{mode:?}"
        );
        if mode == Modulation::Wfm {
            let tone = |channel: usize, hz: f64| {
                let mut a = 0.0;
                let mut b = 0.0;
                for n in 11040..16800 {
                    let phase = std::f64::consts::TAU * hz * n as f64 / 48000.0;
                    let value = reference.frame(n)[channel];
                    a += value * phase.cos();
                    b += value * phase.sin();
                }
                a.hypot(b)
            };
            assert!(tone(0, 997.0) > tone(1, 997.0) * 8.0, "WFM left assignment");
            assert!(
                tone(1, 2203.0) > tone(0, 2203.0) * 8.0,
                "WFM right assignment"
            );
        }
        let mut receiver = kanade_dsp::Receiver::new(options.receiver(manifest.channels)).unwrap();
        let mut input = Vec::new();
        archive
            .reader("iq")
            .unwrap()
            .read_to_end(&mut input)
            .unwrap();
        let decoded: Vec<_> = input
            .chunks(32768)
            .flat_map(|chunk| receiver.process(chunk).unwrap())
            .collect();
        let decoded = if manifest.channels == 1 {
            decoded.chunks_exact(2).map(|x| x[0]).collect::<Vec<_>>()
        } else {
            decoded
        };
        assert_eq!(decoded, baseline.samples, "{mode:?}");
        let report = evaluate_audio(
            &mut archive,
            &baseline,
            &EvaluateOptions {
                delay_ms: Some(0.0),
            },
        )
        .unwrap();
        assert_eq!(report.mid_sdr_improvement_db.value, Some(0.0));
        if mode != Modulation::Wfm {
            assert!(report.processed.measures.side.gain.value.is_none());
        }
    }
}
#[test]
fn all_mono_conversions_precede_modulation_and_keep_their_reference() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.12);
    for method in [MonoSource::Mix, MonoSource::Left, MonoSource::Right] {
        let path = dir.path().join(format!("{method:?}.sigmf"));
        let options = GenerateOptions {
            duration_seconds: 0.12,
            channels: Channels::Mono,
            mono_source: method,
            ..options(Modulation::Wfm)
        };
        generate_audio(&source, &path, &options).unwrap();
        let mut archive = EvaluationArchive::open(&path).unwrap();
        let original = archive.audio("original").unwrap();
        assert_eq!(original.channels, 1);
        let first = (options.padding_seconds * 48_000.0).round() as usize;
        for n in 0..source.frames() {
            let [a, b] = source.frame(n);
            let expected = match method {
                MonoSource::Mix => (a + b) * 0.5,
                MonoSource::Left => a,
                MonoSource::Right => b,
            } as f32;
            assert_eq!(original.samples[first + n], expected);
        }
    }
}
#[test]
fn generated_samples_and_metadata_are_reproducible_and_variation_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.15);
    let mut options = GenerateOptions {
        duration_seconds: 0.15,
        ..options(Modulation::Am)
    };
    options.noise.mode = NoiseMode::Range;
    options.noise.interval_seconds = 0.025;
    options.noise.seed = 0;
    options.noise.range_db = [5.0, 30.0];
    for variation in [Variation::Step, Variation::Continuous] {
        options.noise.variation = variation;
        let a = dir.path().join(format!("{variation:?}-a.sigmf"));
        let b = dir.path().join(format!("{variation:?}-b.sigmf"));
        generate_audio(&source, &a, &options).unwrap();
        generate_audio(&source, &b, &options).unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
        let archive = EvaluationArchive::open(&a).unwrap();
        assert_eq!(archive.manifest.schedule.config.variation, variation);
        assert!(archive.manifest.schedule.points.len() > 4);
    }
}
#[test]
fn wav_and_flac_inputs_decode_without_external_programs() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.18);
    for extension in ["wav", "flac"] {
        let input = dir.path().join(format!("input.{extension}"));
        if extension == "wav" {
            support::wav(&input, &source);
        } else {
            support::flac(&input, &source);
        }
        let decoded = read_audio(&input).unwrap_or_else(|e| panic!("{extension}: {e:?}"));
        assert_eq!(decoded.frames(), source.frames());
        assert!(
            decoded
                .samples
                .iter()
                .zip(&source.samples)
                .all(|(a, b)| (a - b).abs() < 0.00004)
        );
        let output = dir.path().join(format!("{extension}.sigmf"));
        generate(&input, &output, &options(Modulation::Am)).unwrap();
        assert!(EvaluationArchive::open(&output).is_ok());
    }
}
#[test]
fn checksum_damage_is_rejected_and_existing_outputs_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.sigmf");
    let source = support::source(0.12);
    let options = GenerateOptions {
        duration_seconds: 0.12,
        ..options(Modulation::Am)
    };
    generate_audio(&source, &path, &options).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(generate_audio(&source, &path, &options).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let mut archive = tar::Archive::new(std::fs::File::open(&path).unwrap());
    let position = archive
        .entries_with_seek()
        .unwrap()
        .map(|e| e.unwrap())
        .find(|e| e.path().unwrap().to_str().unwrap() == "capture.sigmf-data")
        .unwrap()
        .raw_file_position();
    drop(archive);
    let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.seek(SeekFrom::Start(position + 13)).unwrap();
    file.write_all(&[255]).unwrap();
    drop(file);
    assert!(EvaluationArchive::open(&path).is_err());
}
