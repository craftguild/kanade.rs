use super::*;

fn model(end: u64) -> nr_core::NoiseModelObservation {
    nr_core::NoiseModelObservation {
        slope: 1.0,
        flat: 0.1,
        supplementary_flat: [0.0; 2],
        occupied: false,
        quadrature_applied: false,
        sample: end,
        fft_size: 4096,
        rate: 300_000.0,
    }
}
#[test]
fn delayed_audio_uses_past_evidence_and_history_is_bounded_and_epoch_isolated() {
    let mut history = Evidence::new(4096);
    for n in 1..=80 {
        let stamp = Stamp {
            epoch: 2,
            end_sample: n * 1024,
            rate: 300_000.0,
            delay_samples: 4159,
        };
        let observed = SignalObservations {
            noise_model: Some(model(stamp.end_sample)),
            ..Default::default()
        };
        let (context, _) = history.push(stamp, observed, false);
        if n > 5 {
            let prior = context.noise.unwrap();
            assert_eq!(prior.end_sample, (n - 5) * 1024);
            assert!(prior.matches(context.source));
        } else {
            assert!(context.noise.is_none());
        }
        assert!(history.priors.len() <= 32);
    }
    let (context, _) = history.push(
        Stamp {
            epoch: 3,
            end_sample: 100_000,
            rate: 300_000.0,
            delay_samples: 4159,
        },
        SignalObservations::default(),
        false,
    );
    assert!(context.noise.is_none() && history.priors.is_empty());
}
#[test]
fn pilot_and_mute_follow_fir_and_upstream_delays() {
    let mut history = Evidence::new(11);
    for n in 0..200u64 {
        let observations = SignalObservations {
            delayed_pilot: Some(PilotObservation {
                amplitude: n as f32,
                ..Default::default()
            }),
            ..Default::default()
        };
        let (context, muted) = history.push(
            Stamp {
                epoch: 0,
                end_sample: n + 1,
                rate: 300_000.0,
                delay_samples: 74,
            },
            observations,
            n % 3 == 0,
        );
        if n >= 63 {
            assert_eq!(context.pilot.unwrap().amplitude, (n - 63) as f32);
        } else {
            assert!(context.pilot.is_none());
        }
        if n >= 74 {
            assert_eq!(muted, (n - 74) % 3 == 0);
        } else {
            assert!(muted);
        }
    }
}
