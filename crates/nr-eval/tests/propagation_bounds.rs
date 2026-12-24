use kanade_nr_eval::propagation::{
    Diffraction, PropagationOptions, Reflection, Refraction, Scattering, Shadowing, apply,
};
use num_complex::Complex32;

#[test]
fn default_models_are_valid_and_have_the_documented_order() {
    let options = PropagationOptions {
        reflection: Some(Reflection::default()),
        diffraction: Some(Diffraction::default()),
        scattering: Some(Scattering::default()),
        refraction: Some(Refraction::default()),
        shadowing: Some(Shadowing::default()),
    };
    options.validate(48_000, 12.0).unwrap();
    assert_eq!(
        options.order(),
        [
            "reflection",
            "diffraction",
            "scattering",
            "refraction",
            "shadowing"
        ]
    );
    assert_eq!(
        serde_json::from_str::<PropagationOptions>("{}").unwrap(),
        PropagationOptions::default()
    );
    assert!(serde_json::from_str::<PropagationOptions>("{\"fading\":{}}").is_err());
}
#[test]
fn invalid_domains_and_nonfinite_parameters_are_rejected() {
    let invalid = [
        PropagationOptions {
            reflection: Some(Reflection {
                delay_us: -0.001,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection {
                delay_us: 1000.001,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection {
                level_db: f64::INFINITY,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection {
                phase_deg: f64::NAN,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection {
                doppler_hz: 24_000.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            reflection: Some(Reflection {
                doppler_hz: -24_000.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction {
                variation_v: -0.1,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction {
                fresnel_v: f64::MAX,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction {
                interval: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            diffraction: Some(Diffraction {
                interval: f64::MIN_POSITIVE,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering {
                paths: 0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering {
                paths: 33,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering {
                doppler_hz: -1.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            scattering: Some(Scattering {
                delay_spread_us: f64::NAN,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            refraction: Some(Refraction {
                variation_us: 6.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            refraction: Some(Refraction {
                carrier_hz: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            refraction: Some(Refraction {
                interval: 1e-6,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            shadowing: Some(Shadowing {
                loss_db: 2.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            shadowing: Some(Shadowing {
                loss_db: 120.0,
                ..Default::default()
            }),
            ..Default::default()
        },
        PropagationOptions {
            shadowing: Some(Shadowing {
                variation_db: f64::INFINITY,
                ..Default::default()
            }),
            ..Default::default()
        },
    ];
    for options in invalid {
        assert!(options.validate(48_000, 12.0).is_err(), "{options:?}");
    }
}
#[test]
fn supported_extremes_are_finite_on_short_inputs() {
    let input = vec![Complex32::new(0.1, 0.0); 4];
    for paths in [1, 32] {
        let options = PropagationOptions {
            scattering: Some(Scattering {
                paths,
                delay_spread_us: 1000.0,
                doppler_hz: 0.0,
                ..Default::default()
            }),
            ..Default::default()
        };
        let result = apply(&input, 48_000, &options, u64::MAX).unwrap();
        assert_eq!(result.len(), input.len());
        assert!(result.iter().all(|s| s.re.is_finite() && s.im.is_finite()));
    }
    let options = PropagationOptions {
        reflection: Some(Reflection {
            delay_us: 0.0,
            phase_deg: -450.0,
            doppler_hz: -23_999.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let normalized = PropagationOptions {
        reflection: Some(Reflection {
            phase_deg: 270.0,
            ..options.reflection.clone().unwrap()
        }),
        ..Default::default()
    };
    assert_eq!(
        apply(&input, 48_000, &options, 0).unwrap(),
        apply(&input, 48_000, &normalized, 0).unwrap()
    );
    assert!(apply(&[], 48_000, &PropagationOptions::default(), 0).is_err());
    assert!(apply(&input, 0, &PropagationOptions::default(), 0).is_err());
    assert!(
        apply(
            &[Complex32::new(f32::NAN, 0.0)],
            48_000,
            &PropagationOptions::default(),
            0
        )
        .is_err()
    );
}
