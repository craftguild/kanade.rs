use nr_core::*;
use std::f32::consts::TAU;
use us6738610b1::NoiseDetector;

fn run(rate: f32, noise: f32, error: f32, locked: bool, upper_only: bool) -> QuadratureObservation {
    let mut detector = NoiseDetector::new(rate);
    let mut random = 0xa812_4993u32;
    let mut observations = SignalObservations::default();
    for n in 0..rate as usize {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        let t = n as f32 / rate;
        let phase = TAU * 19_000.0 * t + 0.3;
        let side = if upper_only {
            -0.12 * (TAU * 39_700.0 * t + 0.6).sin()
        } else {
            -0.12 * (TAU * 1700.0 * t).cos() * (2.0 * phase).sin()
        };
        let mut sample = 0.3 * (TAU * 1000.0 * t).sin()
            + side
            + 0.1 * phase.cos()
            + noise * (2.0 * random as f32 / u32::MAX as f32 - 1.0);
        observations.pilot = Some(PilotObservation {
            amplitude: 0.1,
            phase_error: 0.0,
            confidence: 1.0,
            locked,
        });
        observations.pilot_phase = Some(phase + error * 0.5);
        detector.process(&mut Frame {
            original: OriginalIq {
                bytes: &[128, 128],
                rate,
                first_sample: n as u64,
            },
            stamp: Stamp {
                epoch: 0,
                end_sample: n as u64 + 1,
                rate,
                delay_samples: 0,
            },
            signal: Signal::Multiplex(std::slice::from_mut(&mut sample)),
            observations: &mut observations,
        });
    }
    observations.quadrature.unwrap()
}

#[test]
fn quadrature_noise_matches_the_known_white_noise_transfer_and_rejects_program() {
    for rate in [256_000.0, 300_000.0] {
        let quiet = run(rate, 0.0, 0.0, true, false);
        assert_eq!(quiet.status, QuadratureStatus::Usable);
        assert!(
            quiet.noise_power < 2e-6,
            "Wanted signal leaked into Q: {quiet:?}"
        );
        let observed = run(rate, 0.05, 0.0, true, false);
        assert_eq!(observed.status, QuadratureStatus::Usable);
        let expected = 4.0 * (0.05_f32.powi(2) / 3.0) * observed.bandwidth_hz / rate;
        assert!(
            (observed.noise_power / expected - 1.0).abs() < 0.2,
            "{rate}: {observed:?}, expected {expected}"
        );
    }
}

#[test]
fn unavailable_pilot_and_phase_leakage_are_not_zero_noise_measurements() {
    assert_eq!(
        run(256_000.0, 0.05, 0.0, false, false).status,
        QuadratureStatus::Unsynchronized
    );
    let leaked = run(256_000.0, 0.005, 0.3, true, false);
    assert_eq!(leaked.status, QuadratureStatus::SignalLeakage);
    assert_eq!(leaked.confidence, 0.0);
    assert!(leaked.noise_power > 0.0001);
    assert_eq!(
        run(256_000.0, 0.005, 0.0, true, true).status,
        QuadratureStatus::SignalLeakage
    );
}
