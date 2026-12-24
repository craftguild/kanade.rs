use kanade_nr_eval::{
    audio::Audio,
    evaluate::{EvaluateOptions, compare_audio},
};
use std::f64::consts::TAU;
const RATE: u32 = 48_000;
fn signal(time: f64) -> [f64; 2] {
    let envelope = 0.7 + 0.2 * (TAU * 1.13 * time).sin();
    [
        0.1 * envelope
            * ((TAU * (997.0 * time + 31.0 * time * time)).sin()
                + 0.4 * (TAU * 431.0 * time).cos()),
        0.04 * (0.8 + 0.1 * (TAU * 0.7 * time).cos())
            * (TAU * (2731.0 * time + 53.0 * time * time)).sin(),
    ]
}
fn audio(gm: f64, gd: f64, lag: f64, noise: f64) -> Audio {
    let mut random = 7u64;
    let mut samples = Vec::new();
    for n in 0..72_000 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let random = (random >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        let [m, d] = signal((n as f64 - lag) / f64::from(RATE));
        samples.extend([
            (gm * m + gd * d + noise * random) as f32,
            (gm * m - gd * d - noise * random) as f32,
        ]);
    }
    Audio {
        sample_rate: RATE,
        channels: 2,
        samples,
    }
}
#[test]
fn known_m_and_d_gain_is_not_replaced_by_side_energy() {
    let reference = audio(1.0, 1.0, 0.0, 0.0);
    for noise in [0.0, 0.1] {
        let comparison = compare_audio(
            &reference,
            &audio(0.8, 0.4, 0.0, noise),
            [0.2, 1.3],
            &EvaluateOptions {
                delay_ms: Some(0.0),
            },
        )
        .unwrap();
        assert!((comparison.measures.mid.gain.value.unwrap() - 0.8).abs() < 0.001);
        assert!(
            (comparison.measures.side.gain.value.unwrap() - 0.4).abs() < 0.015,
            "{:?}",
            comparison.measures
        );
        assert!((comparison.measures.relative_side_gain.value.unwrap() - 0.5).abs() < 0.02);
        if noise > 0.0 {
            assert!(comparison.measures.side.residual_rms.value.unwrap() > 0.02);
        }
    }
}
#[test]
fn mono_collapse_and_swapped_channels_are_identified() {
    let reference = audio(1.0, 1.0, 0.0, 0.0);
    let options = EvaluateOptions {
        delay_ms: Some(0.0),
    };
    let mono = compare_audio(&reference, &audio(1.0, 0.0, 0.0, 0.0), [0.2, 1.3], &options).unwrap();
    assert!(mono.measures.mono_collapse);
    assert_eq!(mono.channel_structure, "dual-mono");
    assert_eq!(mono.measures.side.gain.value, Some(0.0));
    let swapped = compare_audio(
        &reference,
        &audio(1.0, -1.0, 0.0, 0.0),
        [0.2, 1.3],
        &options,
    )
    .unwrap();
    assert!(swapped.measures.side_polarity_reversed);
    assert!((swapped.measures.side.gain.value.unwrap() - 1.0).abs() < 1e-6);
    assert!(swapped.measures.side.reference_error_rms > 0.04);
}
#[test]
fn automatic_and_manual_fractional_delays_recover_the_same_gain() {
    let reference = audio(1.0, 1.0, 0.0, 0.0);
    for lag in [0.0, 137.0, 655.36] {
        let observed = audio(0.8, 0.6, lag, 0.0);
        for delay_ms in [None, Some(lag * 1000.0 / f64::from(RATE))] {
            let result = compare_audio(
                &reference,
                &observed,
                [0.2, 1.3],
                &EvaluateOptions { delay_ms },
            )
            .unwrap();
            assert!(
                (result.alignment.delay_samples - lag).abs() < 0.1,
                "{:?}",
                result.alignment
            );
            assert!((result.measures.mid.gain.value.unwrap() - 0.8).abs() < 0.002);
            assert!((result.measures.side.gain.value.unwrap() - 0.6).abs() < 0.002);
        }
    }
}
#[test]
fn mono_and_silent_references_report_undefined_stereo_without_nan() {
    let mut mono = audio(1.0, 0.0, 0.0, 0.0);
    mono.samples = mono.samples.chunks_exact(2).map(|s| s[0]).collect();
    mono.channels = 1;
    let observed = audio(1.0, 0.0, 0.0, 0.1);
    let result = compare_audio(&mono, &observed, [0.2, 1.3], &EvaluateOptions::default()).unwrap();
    assert!(result.measures.side.gain.value.is_none());
    assert!(result.measures.side.reference_sdr_db.value.is_none());
    assert!(result.measures.side.output_rms > 0.02);
    let silent = Audio {
        samples: vec![0.0; 72_000],
        channels: 1,
        sample_rate: RATE,
    };
    let result = compare_audio(&silent, &silent, [0.2, 1.3], &EvaluateOptions::default()).unwrap();
    assert!(result.measures.mid.gain.value.is_none());
    assert!(serde_json::to_string(&result).is_ok());
}
#[test]
fn side_only_reference_does_not_require_a_mid_signal() {
    let reference = audio(0.0, 1.0, 0.0, 0.0);
    let result = compare_audio(
        &reference,
        &audio(0.0, 0.75, 0.0, 0.0),
        [0.2, 1.3],
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    assert!(result.measures.mid.gain.value.is_none());
    assert!((result.measures.side.gain.value.unwrap() - 0.75).abs() < 1e-6);
    assert!(result.measures.relative_side_gain.value.is_none());
}

#[test]
fn collinear_mid_and_side_do_not_produce_fabricated_independent_gains() {
    let mut left_only = audio(1.0, 0.0, 0.0, 0.0);
    for pair in left_only.samples.chunks_exact_mut(2) {
        pair[1] = 0.0;
    }
    let result = compare_audio(
        &left_only,
        &left_only,
        [0.2, 1.3],
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    assert!(result.measures.mid.gain.value.is_none());
    assert!(result.measures.side.gain.value.is_none());
    assert!(result.measures.relative_side_gain.value.is_none());
}

#[test]
fn channel_crossfeed_is_separate_from_wanted_gain_and_attenuation_error() {
    let reference = audio(1.0, 1.0, 0.0, 0.0);
    let mut observed = reference.clone();
    for pair in observed.samples.chunks_exact_mut(2) {
        let mid = (f64::from(pair[0]) + f64::from(pair[1])) * 0.5;
        let side = (f64::from(pair[0]) - f64::from(pair[1])) * 0.5;
        let m = 0.8 * mid + 0.2 * side;
        let d = 0.6 * side + 0.3 * mid;
        pair[0] = (m + d) as f32;
        pair[1] = (m - d) as f32;
    }
    let result = compare_audio(
        &reference,
        &observed,
        [0.2, 1.3],
        &EvaluateOptions {
            delay_ms: Some(0.0),
        },
    )
    .unwrap();
    for (value, expected) in [
        (&result.measures.mid.gain, 0.8),
        (&result.measures.side.gain, 0.6),
        (&result.measures.mid_to_side, 0.3),
        (&result.measures.side_to_mid, 0.2),
    ] {
        assert!((value.value.unwrap() - expected).abs() < 1e-6);
    }
    assert!(result.measures.side.reference_error_rms > 0.005);
    assert!(result.measures.side.residual_rms.value.unwrap() < 1e-8);
}
