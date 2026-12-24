use nr_core::*;
use nr_cross_spectrum::SidebandEvidence;
use num_complex::Complex32;

#[test]
fn received_side_only_content_can_be_protected_without_inventing_mid_audio() {
    const RATE: f32 = 256_000.0;
    let mut protection = SidebandEvidence::new(RATE, 512, 128);
    let mut bins = vec![Complex32::default(); 512];
    let mut powers = vec![0.0; 257];
    let mut current = powers.clone();
    let mut noise = vec![1.0; 257];
    let mut reference = noise.clone();
    let mut presence = powers.clone();
    let mut shape = noise.clone();
    let mut targets = vec![0.12; 257];
    let carrier = 76;
    // A cosine-referenced pilot at the window center has a -sine carrier.
    bins[carrier - 10] = Complex32::new(0.0, 5.0);
    bins[carrier + 10] = Complex32::new(0.0, 5.0);
    let phase = std::f32::consts::TAU * 19_000.0 / RATE * 255.0;
    let mut observations = SignalObservations {
        pilot_phase: Some(phase),
        pilot: Some(PilotObservation {
            locked: true,
            confidence: 1.0,
            amplitude: 0.1,
            phase_error: 0.0,
        }),
        ..Default::default()
    };
    for n in 0..1000 {
        targets.fill(0.12);
        protection.process(&mut Frame {
            original: OriginalIq {
                bytes: &[128, 128],
                rate: RATE,
                first_sample: 0,
            },
            stamp: Stamp {
                rate: RATE,
                end_sample: (n + 1) * 128,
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
                hop: 128,
                mode: SpectralMode::WideSide,
            }),
            observations: &mut observations,
        });
    }
    assert!(targets[carrier - 10] > 0.8 && targets[carrier + 10] > 0.8);
    assert!(
        bins[..20]
            .iter()
            .all(|value| *value == Complex32::default())
    );
    assert!(targets.iter().all(|gain| *gain <= 1.0));
    assert_eq!(targets[carrier + 25], 0.12);
}
