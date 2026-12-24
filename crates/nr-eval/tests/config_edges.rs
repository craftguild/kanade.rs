use kanade_nr_eval::config::{Channels, GenerateOptions, Modulation, Pilot};

#[test]
fn generator_rejects_nonfinite_and_out_of_domain_parameters() {
    for value in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(
            GenerateOptions {
                start_seconds: value,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            GenerateOptions {
                padding_seconds: value,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            GenerateOptions {
                duration_seconds: value,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    assert!(
        GenerateOptions {
            duration_seconds: 0.0,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    for value in [f32::NAN, f32::INFINITY, -0.001, 1.001] {
        assert!(
            GenerateOptions {
                am_depth: value,
                ..GenerateOptions::for_mode(Modulation::Am)
            }
            .validate()
            .is_err()
        );
    }
    for value in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(
            GenerateOptions {
                deviation_hz: value,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    for iq_rate in [900_001, 2_400_000] {
        GenerateOptions {
            iq_rate,
            ..Default::default()
        }
        .validate()
        .unwrap();
    }
    for iq_rate in [900_000, 2_400_001] {
        assert!(
            GenerateOptions {
                iq_rate,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    for am_depth in [0.0, 1.0] {
        GenerateOptions {
            am_depth,
            padding_seconds: 0.0,
            ..GenerateOptions::for_mode(Modulation::Am)
        }
        .validate()
        .unwrap();
    }
}

#[test]
fn finite_but_unaddressable_padding_is_rejected_before_synthesis() {
    assert!(
        GenerateOptions {
            padding_seconds: f64::MAX,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        GenerateOptions {
            padding_seconds: usize::MAX as f64 / 48_000.0,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
}

#[test]
fn explicit_stereo_requires_wfm_or_am_and_pilot_while_auto_retains_legacy_channels() {
    for mode in [
        Modulation::Nfm,
        Modulation::Dsb,
        Modulation::Usb,
        Modulation::Lsb,
    ] {
        let options = GenerateOptions {
            channels: Channels::Stereo,
            ..GenerateOptions::for_mode(mode)
        };
        assert!(options.resolved_channels(2).is_err());
    }
    let am = GenerateOptions::for_mode(Modulation::Am);
    assert_eq!(am.resolved_channels(2).unwrap(), 1);
    assert_eq!(
        GenerateOptions {
            channels: Channels::Stereo,
            ..am
        }
        .resolved_channels(2)
        .unwrap(),
        2
    );
    let options = GenerateOptions {
        pilot: Pilot::Off,
        ..Default::default()
    };
    assert_eq!(options.resolved_channels(1).unwrap(), 1);
    assert!(options.resolved_channels(2).is_err());
    let options = GenerateOptions {
        channels: Channels::Mono,
        pilot: Pilot::On,
        ..Default::default()
    };
    assert_eq!(options.resolved_channels(2).unwrap(), 1);
    assert!(options.pilot_enabled(1));
}
