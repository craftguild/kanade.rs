use kanade_nr_eval::{
    audio::Audio,
    evaluate::{EvaluateOptions, compare_audio},
};
use std::f64::consts::TAU;

fn signal(lag: f64) -> Audio {
    Audio {
        sample_rate: 48_000,
        channels: 1,
        samples: (0..72_000)
            .map(|n| {
                let t = (n as f64 - lag) / 48_000.0;
                (0.1 * (1.0 + 0.5 * (TAU * 2.137 * t).sin())
                    * (TAU * (941.0 * t + 137.0 * t * t)).sin()) as f32
            })
            .collect(),
    }
}

#[test]
fn automatic_alignment_handles_negative_delays_and_both_search_endpoints() {
    let reference = signal(0.0);
    for lag in [-24_000.0, -655.36, -137.0, 24_000.0] {
        let result = compare_audio(
            &reference,
            &signal(lag),
            [0.55, 0.95],
            &EvaluateOptions::default(),
        )
        .unwrap();
        assert!(
            (result.alignment.delay_samples - lag).abs() < 0.1,
            "lag {lag}: {:?}",
            result.alignment
        );
        assert!(
            result.alignment.delay_samples.abs() <= 24_000.0,
            "{:?}",
            result.alignment
        );
        assert!((result.measures.mid.gain.value.unwrap() - 1.0).abs() < 0.003);
    }
}

#[test]
fn alignment_rejects_missing_coverage_and_nonfinite_manual_delays() {
    let reference = signal(0.0);
    for delay in [-0.1, 0.1, f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(
            compare_audio(
                &reference,
                &reference,
                [0.0, 1.5],
                &EvaluateOptions {
                    delay_ms: Some(delay)
                }
            )
            .is_err(),
            "delay {delay}"
        );
    }
    let identity = compare_audio(
        &reference,
        &reference,
        [0.0, 1.5],
        &EvaluateOptions::default(),
    )
    .unwrap();
    assert_eq!(identity.alignment.delay_samples, 0.0);
}

#[test]
fn empty_rounded_intervals_and_intervals_past_the_reference_are_rejected() {
    let reference = signal(0.0);
    for interval in [
        [0.5, 0.5],
        [0.5, 0.5 + 0.1 / 48_000.0],
        [1.5, 1.5 + 1.0 / 48_000.0],
        [-0.1, 0.5],
        [0.0, f64::INFINITY],
    ] {
        assert!(
            compare_audio(
                &reference,
                &reference,
                interval,
                &EvaluateOptions::default()
            )
            .is_err(),
            "{interval:?}"
        );
    }
}

#[test]
fn a_short_reference_has_undefined_band_statistics_without_nonfinite_scores() {
    let short = Audio {
        samples: vec![0.1; 48],
        channels: 1,
        sample_rate: 48_000,
    };
    let result = compare_audio(
        &short,
        &short,
        [0.0, 0.001],
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    assert!(
        result
            .bands
            .iter()
            .all(|b| b.measures.mid.gain.value.is_none())
    );
    assert!(result.measures.mid.reference_sdr_db.value.is_none());
    assert!(result.measures.side.gain.value.is_none());
    assert!(serde_json::to_string(&result).is_ok());
}
