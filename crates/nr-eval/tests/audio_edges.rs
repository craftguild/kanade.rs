#[path = "support/audio.rs"]
mod support;
use kanade_nr_eval::audio::{Audio, read_audio, read_interval};

#[test]
fn invalid_pcm_is_rejected_at_the_public_boundary() {
    let valid = support::source(0.01);
    for audio in [
        Audio {
            channels: 0,
            ..valid.clone()
        },
        Audio {
            channels: 3,
            ..valid.clone()
        },
        Audio {
            sample_rate: 0,
            ..valid.clone()
        },
        Audio {
            samples: vec![],
            ..valid.clone()
        },
        Audio {
            samples: vec![0.0],
            ..valid.clone()
        },
        Audio {
            samples: vec![f32::NAN, 0.0],
            ..valid.clone()
        },
        Audio {
            samples: vec![0.0, f32::INFINITY],
            ..valid.clone()
        },
    ] {
        assert!(audio.validate().is_err());
        assert!(audio.to_rate(48_000).is_err());
    }
    assert!(valid.to_rate(0).is_err());
}

#[test]
fn resampling_must_not_return_success_with_empty_pcm() {
    let single = Audio {
        sample_rate: 384_000,
        channels: 1,
        samples: vec![0.1],
    };
    assert!(single.to_rate(48_000).is_err());
}

#[test]
fn source_interval_includes_its_last_sample_but_not_a_sample_beyond_it() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.1);
    for extension in ["wav", "flac"] {
        let path = dir.path().join(format!("source.{extension}"));
        if extension == "wav" {
            support::wav(&path, &source);
        } else {
            support::flac(&path, &source);
        }
        let selected = read_interval(&path, 0.05, 0.05).unwrap();
        assert_eq!(selected.frames(), 2400);
        assert!((selected.samples[0] - source.samples[4800]).abs() < 0.00004);
        assert!(read_interval(&path, 0.05, 0.05 + 1.0 / 48_000.0).is_err());
        assert!(read_interval(&path, 0.1, 1.0 / 48_000.0).is_err());
        assert!(read_interval(&path, 0.0, 0.1 / 48_000.0).is_err());
    }
}

#[test]
fn truncated_or_nonfinite_wav_is_rejected_instead_of_shortened_silently() {
    let dir = tempfile::tempdir().unwrap();
    let source = support::source(0.1);
    let path = dir.path().join("truncated.wav");
    support::wav(&path, &source);
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(file.metadata().unwrap().len() - 800).unwrap();
    assert!(read_audio(&path).is_err());
    let path = dir.path().join("nonfinite.wav");
    let mut source = source;
    source.samples[10] = f32::NAN;
    support::wav(&path, &source);
    assert!(read_audio(&path).is_err());
}
