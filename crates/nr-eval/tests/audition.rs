#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::{
    archive::EvaluationArchive,
    audio::{Audio, read_audio, write_wav},
    config::{GenerateOptions, Modulation},
    generate::{generate, generate_wav},
    noise::{NoiseMode, Variation},
};

#[test]
fn wav_and_flac_auditions_match_sigmf_baselines_for_every_modulator() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.12);
    for (index, mode) in [
        Modulation::Wfm,
        Modulation::Nfm,
        Modulation::Am,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ]
    .into_iter()
    .enumerate()
    {
        let extension = if index % 2 == 0 { "wav" } else { "flac" };
        let input = dir.path().join(format!("source-{index}.{extension}"));
        if extension == "wav" {
            support::wav(&input, &source);
        } else {
            support::flac(&input, &source);
        }
        let output = dir.path().join(format!("audition-{index}.wav"));
        let reference = dir.path().join(format!("reference-{index}.sigmf"));
        let mut options = GenerateOptions {
            duration_seconds: 0.12,
            padding_seconds: 0.1,
            iq_rate: 1_024_000,
            ..GenerateOptions::for_mode(mode)
        };
        options.noise.mode = NoiseMode::Range;
        options.noise.range_db = [5.0, 25.0];
        options.noise.interval_seconds = 0.025;
        options.noise.variation = if index % 2 == 0 {
            Variation::Continuous
        } else {
            Variation::Step
        };
        let audition = generate_wav(&input, &output, &options).unwrap();
        let manifest = generate(&input, &reference, &options).unwrap();
        let mut archive = EvaluationArchive::open(&reference).unwrap();
        let baseline = archive.audio("baseline").unwrap();
        let actual = read_audio(&output).unwrap();
        assert_eq!(actual.samples, baseline.samples, "{mode:?}");
        assert_eq!(actual.channels, manifest.channels);
        assert_eq!(actual.sample_rate, 48_000);
        assert_eq!(actual.frames(), audition.frames);
        assert_eq!(actual.channels, audition.channels);
        assert_eq!(actual.sample_rate, audition.sample_rate);
        assert_eq!(
            audition.quantization.components,
            manifest.quantization.components
        );
        assert_eq!(
            audition.quantization.squared_error,
            manifest.quantization.squared_error
        );
        assert_eq!(audition.quantization.clipped_components, 0);
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 18);
}

#[test]
fn float_wav_roundtrip_preserves_samples_and_failed_writes_preserve_files() {
    let dir = tempfile::tempdir().unwrap();
    for channels in [1, 2] {
        let audio = Audio {
            sample_rate: 48_000,
            channels,
            samples: vec![-1.2, 0.0, 0.25, 1.5],
        };
        let path = dir.path().join(format!("{channels}.wav"));
        write_wav(&path, &audio).unwrap();
        assert_eq!(read_audio(&path).unwrap().samples, audio.samples);
        let before = std::fs::read(&path).unwrap();
        assert!(write_wav(&path, &audio).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(
            generate_wav(
                &dir.path().join("missing.flac"),
                &path,
                &GenerateOptions::default()
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    let invalid = Audio {
        sample_rate: 48_000,
        channels: 1,
        samples: vec![f32::NAN],
    };
    assert!(write_wav(&dir.path().join("invalid.wav"), &invalid).is_err());
    let invalid = Audio {
        sample_rate: u32::MAX,
        channels: 1,
        samples: vec![0.0],
    };
    assert!(write_wav(&dir.path().join("rate.wav"), &invalid).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn failed_audition_leaves_no_partial_wav_or_sigmf() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("silent.flac");
    support::flac(
        &input,
        &Audio {
            samples: vec![0.0; 4800],
            sample_rate: 48_000,
            channels: 1,
        },
    );
    let output = dir.path().join("output.wav");
    assert!(
        generate_wav(
            &input,
            &output,
            &GenerateOptions {
                duration_seconds: 0.1,
                ..GenerateOptions::for_mode(Modulation::Dsb)
            }
        )
        .is_err()
    );
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
