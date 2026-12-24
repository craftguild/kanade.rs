use super::*;

#[test]
fn analysis_clock_counts_decimated_samples_from_the_first_available_input() {
    let mut nr = NoiseReduction::new(Mode::Am, true, 75_000.0, 9_000.0, AudioMode::Mono);
    let source = [128u8; 130];
    for (index, end) in [1usize, 33, 65].into_iter().enumerate() {
        nr.iq(
            Complex32::new(0.2, 0.0),
            OriginalIq {
                bytes: &source[..end * 2],
                rate: 2_400_000.0,
                first_sample: 0,
            },
            7,
        );
        let stamp = nr.stamp(7);
        assert_eq!(stamp.end_sample, index as u64 + 1);
        assert_eq!(stamp.rate, 75_000.0);
        assert_eq!(stamp.epoch, 7);
    }
}

#[test]
fn standard_side_gate_recovers_treble_symmetrically_without_amplification() {
    // This sample rate places the 38 kHz carrier and test frequencies on bins.
    let rate = 256_000.0;
    let mut gate = SideGate::new(rate, 512, AudioMode::Auto);
    let mut observations = SignalObservations {
        pilot: Some(nr_core::PilotObservation {
            locked: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut bins = [Complex32::default(); 512];
    let [
        mut powers,
        mut current_powers,
        mut noise,
        mut reference,
        mut presence,
        mut shape,
    ] = [[0.0; 257]; 6];
    let mut targets = [0.12; 257];
    targets[76] = 0.4;
    targets[92] = 0.95;
    gate.process(&mut Frame {
        original: OriginalIq {
            bytes: &[],
            rate,
            first_sample: 0,
        },
        stamp: Stamp {
            rate,
            ..Default::default()
        },
        signal: Signal::Spectrum(nr_core::SpectralFrame {
            bins: &mut bins,
            powers: &mut powers,
            current_powers: &mut current_powers,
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
    assert_eq!(targets[45], 0.12);
    assert_eq!(targets[107], 0.12);
    assert_eq!(targets[69], 0.18);
    assert_eq!(targets[83], 0.18);
    assert_eq!(targets[76], 0.4);
    assert_eq!(targets[92], 1.0);
    let treble = 0.18 * 10.0_f32.powf(1.0 / 20.0);
    assert!((targets[60] - treble).abs() < 1e-6);
    assert!((targets[94] - treble).abs() < 1e-6);
    assert_eq!(targets[68], targets[84]);
    assert!(targets[68] > 0.18 && targets[68] < treble);
}
