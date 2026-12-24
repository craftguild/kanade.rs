use nr_core::*;
use nr_log_mmse::LogMmse;
use num_complex::Complex32;

#[test]
fn reconstruction_preserves_a_tone_suppresses_noise_and_never_amplifies() {
    let mut estimator = LogMmse::new(8000.0, 64, 16, 2000.0);
    let mut bins = vec![Complex32::new(4.0, 0.0); 64];
    bins[8] = Complex32::new(100.0, 0.0);
    let mut powers = vec![16.0; 33];
    powers[8] = 10_000.0;
    let mut current = powers.clone();
    let mut noise = vec![16.0; 33];
    let mut reference = noise.clone();
    let mut presence = vec![0.0; 33];
    presence[8] = 0.9;
    let mut shape = vec![0.0; 33];
    let mut targets = vec![1.0; 33];
    for n in 0..100 {
        estimator.process(&mut Frame {
            original: OriginalIq {
                bytes: &[0, 0],
                rate: 8000.0,
                first_sample: 0,
            },
            stamp: Stamp {
                rate: 8000.0,
                end_sample: (n + 1) * 16,
                epoch: 0,
                delay_samples: 0,
            },
            signal: Signal::Spectrum(SpectralFrame {
                bins: &mut bins,
                powers: &mut powers,
                current_powers: &mut current,
                noise: &mut noise,
                reference: &mut reference,
                presence: &mut presence,
                shape: &mut shape,
                targets: &mut targets,
                hop: 16,
                mode: SpectralMode::Narrow,
            }),
            observations: &mut SignalObservations::default(),
        });
    }
    assert!(targets[8] > 0.95);
    assert!(targets[2] <= 0.21);
    assert!(
        targets
            .iter()
            .all(|gain| gain.is_finite() && *gain > 0.0 && *gain <= 1.0)
    );
}
