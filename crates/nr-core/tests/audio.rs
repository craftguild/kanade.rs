use nr_core::{AudioNoisePrior, NoiseModelObservation, Stamp};

fn model(size: usize) -> NoiseModelObservation {
    NoiseModelObservation {
        slope: 0.002 * 300_000.0 * size as f32 * 0.25,
        flat: 0.001 * 300_000.0 * size as f32 * 0.25,
        supplementary_flat: [0.0; 2],
        occupied: false,
        quadrature_applied: false,
        sample: 8192,
        fft_size: size,
        rate: 300_000.0,
    }
}
#[test]
fn periodogram_to_psd_is_independent_of_fft_size() {
    for size in [512, 4096] {
        let prior = AudioNoisePrior::from_model(7, model(size)).unwrap();
        assert!((prior.slope - 0.002).abs() < 1e-9);
        assert!((prior.flat - 0.001).abs() < 1e-9);
        assert_eq!(prior.window_samples, size);
    }
}
#[test]
fn prior_requires_matching_epoch_rate_and_available_source_time() {
    let prior = AudioNoisePrior::from_model(7, model(4096)).unwrap();
    let stamp = Stamp {
        epoch: 7,
        end_sample: 8192 + 4096 + 63,
        rate: 300_000.0,
        delay_samples: 4096 + 63,
    };
    assert!(prior.matches(stamp));
    assert!(!prior.matches(Stamp { epoch: 8, ..stamp }));
    assert!(!prior.matches(Stamp {
        rate: 256_000.0,
        ..stamp
    }));
    assert!(!prior.matches(Stamp {
        end_sample: stamp.end_sample - 1,
        ..stamp
    }));
    assert!(prior.matches(Stamp {
        end_sample: stamp.end_sample + 4096,
        ..stamp
    }));
    assert!(!prior.matches(Stamp {
        end_sample: stamp.end_sample + 4097,
        ..stamp
    }));
    assert!(!prior.matches(Stamp {
        end_sample: 1,
        ..stamp
    }));
    for value in [0.0, f32::NAN, f32::INFINITY, -1.0] {
        assert!(
            AudioNoisePrior::from_model(
                7,
                NoiseModelObservation {
                    rate: value,
                    ..model(4096)
                }
            )
            .is_none()
        );
    }
    assert!(
        AudioNoisePrior::from_model(
            7,
            NoiseModelObservation {
                slope: 0.0,
                flat: 0.0,
                ..model(4096)
            }
        )
        .is_none()
    );
}
