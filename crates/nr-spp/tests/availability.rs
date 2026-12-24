use nr_core::*;
use nr_spp::NoiseTracker;
use num_complex::Complex32;

#[test]
fn a_newly_available_reference_rebases_noise_without_stagnating_and_resets() {
    let mut tracker = NoiseTracker::new(8000.0, 64, 16, 1000.0);
    let mut bins = vec![Complex32::default(); 64];
    let mut powers = vec![0.0; 33];
    let mut current = powers.clone();
    let mut noise = powers.clone();
    let mut reference = powers.clone();
    let mut presence = powers.clone();
    let mut shape = powers.clone();
    let mut targets = powers.clone();
    for level in [1e-8_f32, 16.0, 64.0] {
        bins.fill(Complex32::new(level.sqrt(), 0.0));
        reference.fill(level);
        tracker.process(&mut Frame {
            original: OriginalIq {
                bytes: &[128, 128],
                rate: 8000.0,
                first_sample: 0,
            },
            stamp: Stamp {
                rate: 8000.0,
                end_sample: 64,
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
        assert!(
            (noise[4] / level - 1.0).abs() < 0.05,
            "Independent reference was clipped: {} vs {level}",
            noise[4]
        );
    }
    tracker.reset();
    bins.fill(Complex32::new(2.0, 0.0));
    reference.fill(4.0);
    tracker.process(&mut Frame {
        original: OriginalIq {
            bytes: &[128, 128],
            rate: 8000.0,
            first_sample: 0,
        },
        stamp: Stamp {
            rate: 8000.0,
            end_sample: 64,
            epoch: 1,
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
    assert!((noise[4] - 4.0).abs() < 1e-5);
}
