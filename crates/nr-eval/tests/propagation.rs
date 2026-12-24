use kanade_nr_eval::propagation::{
    Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing, apply,
    knife_edge_loss_db,
};
use num_complex::Complex32;
use std::f64::consts::TAU;

fn tone(rate: u32, hz: f64, frames: usize) -> Vec<Complex32> {
    (0..frames)
        .map(|n| {
            let phase = TAU * hz * n as f64 / f64::from(rate);
            Complex32::new(phase.cos() as f32, phase.sin() as f32)
        })
        .collect()
}
#[test]
fn disabled_models_and_identity_parameters_preserve_iq_exactly() {
    let input = tone(300_000, 10_000.0, 2048);
    for options in [
        PropagationOptions::default(),
        PropagationOptions {
            refraction: Some(Refraction {
                delay_us: 0.0,
                variation_us: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction {
                fresnel_v: -1.0,
                variation_v: 0.0,
                ..Default::default()
            }),
            shadowing: Some(Shadowing {
                loss_db: 0.0,
                variation_db: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        },
    ] {
        assert_eq!(apply(&input, 300_000, &options, 1).unwrap(), input);
    }
}
#[test]
fn reflection_adds_and_cancels_coherent_iq_instead_of_adding_audio_noise() {
    let input = tone(48_000, 1000.0, 2048);
    for phase_deg in [0.0, 180.0] {
        let options = PropagationOptions {
            reflection: Some(Reflection {
                delay_us: 0.0,
                level_db: 0.0,
                phase_deg,
                doppler_hz: 0.0,
            }),
            ..Default::default()
        };
        let output = apply(&input, 48_000, &options, 1).unwrap();
        for (a, b) in input.iter().zip(output) {
            let wanted = if phase_deg == 0.0 {
                *a * 2.0
            } else {
                Complex32::default()
            };
            assert!((b - wanted).norm() < 1e-6);
        }
    }
}
#[test]
fn reflection_preserves_fractional_delay_phase_and_signed_doppler() {
    let rate = 300_000;
    let input = tone(rate, 10_000.0, 4096);
    for doppler_hz in [-20.0, 20.0] {
        let options = PropagationOptions {
            reflection: Some(Reflection {
                delay_us: 5.0,
                level_db: -6.0,
                phase_deg: 90.0,
                doppler_hz,
            }),
            ..Default::default()
        };
        let output = apply(&input, rate, &options, 1).unwrap();
        for n in 64..input.len() - 64 {
            let phase = std::f64::consts::FRAC_PI_2 - TAU * 10_000.0 * 5e-6
                + TAU * doppler_hz * n as f64 / f64::from(rate);
            let gain =
                Complex32::new(phase.cos() as f32, phase.sin() as f32) * 10f32.powf(-6.0 / 20.0);
            assert!((output[n] - input[n] * (Complex32::new(1.0, 0.0) + gain)).norm() < 0.00003);
        }
    }
}
#[test]
fn integer_delays_use_zero_extension_and_preserve_length() {
    let input = vec![Complex32::new(1.0, 0.0); 64];
    let options = PropagationOptions {
        refraction: Some(Refraction {
            delay_us: 1000.0,
            variation_us: 0.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let output = apply(&input, 48_000, &options, 1).unwrap();
    assert_eq!(output.len(), 64);
    assert!(output[..48].iter().all(|s| *s == Complex32::default()));
    assert!(output[48..].iter().all(|s| *s == Complex32::new(1.0, 0.0)));
}
#[test]
fn knife_edge_known_losses_and_fixed_shadow_attenuation_are_correct() {
    assert_eq!(knife_edge_loss_db(-1.0), 0.0);
    assert_eq!(knife_edge_loss_db(-0.78), 0.0);
    assert!((knife_edge_loss_db(0.0) - 6.0329).abs() < 0.0001);
    assert!((knife_edge_loss_db(1.0) - 13.9257).abs() < 0.0001);
    let input = tone(48_000, 1000.0, 2048);
    let options = PropagationOptions {
        shadowing: Some(Shadowing {
            loss_db: 6.020599913279624,
            variation_db: 0.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let output = apply(&input, 48_000, &options, 1).unwrap();
    assert_eq!(output, input.iter().map(|s| *s * 0.5).collect::<Vec<_>>());
}
#[test]
fn models_are_repeatable_and_random_streams_are_independent() {
    let input = tone(48_000, 1000.0, 12_000);
    let scattered = PropagationOptions {
        scattering: Some(Scattering::default()),
        ..Default::default()
    };
    let a = apply(&input, 48_000, &scattered, 0).unwrap();
    assert_eq!(a, apply(&input, 48_000, &scattered, 0).unwrap());
    assert_ne!(a, apply(&input, 48_000, &scattered, u64::MAX).unwrap());
    let mut with_identity = scattered.clone();
    with_identity.diffraction = Some(Diffraction {
        fresnel_v: -1.0,
        variation_v: 0.0,
        ..Default::default()
    });
    assert_eq!(a, apply(&input, 48_000, &with_identity, 0).unwrap());
    let shadowed = PropagationOptions {
        shadowing: Some(Shadowing::default()),
        ..Default::default()
    };
    assert_eq!(
        apply(&a, 48_000, &shadowed, 0).unwrap(),
        apply(
            &input,
            48_000,
            &PropagationOptions {
                shadowing: shadowed.shadowing,
                ..scattered
            },
            0
        )
        .unwrap()
    );
}
#[test]
fn refraction_changes_phase_with_bounded_doppler_and_preserves_constant_envelope() {
    let input = vec![Complex32::new(1.0, 0.0); 144_000];
    let options = PropagationOptions {
        refraction: Some(Refraction::default()),
        ..Default::default()
    };
    let output = apply(&input, 48_000, &options, 1).unwrap();
    let mut max_hz = 0.0_f64;
    for n in 64..output.len() - 64 {
        assert!((output[n].norm() - 1.0).abs() < 0.00001);
        let hz = f64::from((output[n] * output[n - 1].conj()).arg()) * 48_000.0 / TAU;
        max_hz = max_hz.max(hz.abs());
    }
    assert!(max_hz > 0.1 && max_hz < 7.51, "{max_hz}");
}
#[test]
fn scattered_power_is_distributed_over_paths_without_instantaneous_normalization() {
    let input = vec![Complex32::new(1.0, 0.0); 48_000];
    let options = PropagationOptions {
        scattering: Some(Scattering {
            delay_spread_us: 0.0,
            doppler_hz: 200.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut power = 0.0;
    let mut varied = false;
    for seed in 0..8 {
        let output = apply(&input, 48_000, &options, seed).unwrap();
        power += output
            .iter()
            .zip(&input)
            .map(|(a, b)| f64::from((*a - *b).norm_sqr()))
            .sum::<f64>()
            / input.len() as f64;
        varied |= output
            .windows(2)
            .any(|s| (s[0].norm() - s[1].norm()).abs() > 0.001);
    }
    assert!((power / 8.0 - 0.1).abs() < 0.025, "{}", power / 8.0);
    assert!(varied);
}
