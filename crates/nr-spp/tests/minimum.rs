use nr_core::*;
use nr_spp::MinimumStatistics;
use num_complex::Complex32;
fn observe(stage: &mut MinimumStatistics, level: f32) -> Vec<f32> {
    let mut bins = vec![Complex32::new(level.sqrt(), 0.0); 64];
    bins[8] = Complex32::new(32.0, 0.0);
    let mut powers = vec![0.0; 33];
    let mut noise = powers.clone();
    let mut current = powers.clone();
    let mut reference = powers.clone();
    let mut presence = powers.clone();
    let mut shape = powers.clone();
    let mut targets = powers.clone();
    stage.process(&mut Frame {
        original: OriginalIq {
            bytes: &[128, 128],
            rate: 8000.0,
            first_sample: 0,
        },
        stamp: Stamp {
            rate: 8000.0,
            ..Default::default()
        },
        observations: &mut SignalObservations::default(),
        signal: Signal::Spectrum(SpectralFrame {
            bins: &mut bins,
            powers: &mut powers,
            noise: &mut noise,
            current_powers: &mut current,
            reference: &mut reference,
            presence: &mut presence,
            shape: &mut shape,
            targets: &mut targets,
            hop: 16,
            mode: SpectralMode::Narrow,
        }),
    });
    noise
}
#[test]
fn bootstrap_protects_tones_and_old_minima_expire() {
    let mut stage = MinimumStatistics::new(8000.0, 64, 16, 3200.0);
    let first = observe(&mut stage, 1.0);
    assert!((first[3] - 1.5).abs() < 1e-5);
    assert!(
        first[8] < 2.0,
        "A tone must not initialize its own noise level"
    );
    for _ in 0..1400 {
        observe(&mut stage, 4.0);
    }
    let changed = observe(&mut stage, 4.0);
    assert!(
        (changed[3] - 6.0).abs() < 0.02,
        "Old minima did not expire: {changed:?}"
    );
    stage.reset();
    assert_eq!(observe(&mut stage, 1.0), first);
    stage.reset();
    assert!(
        observe(&mut stage, 0.0)
            .iter()
            .all(|p| p.is_finite() && *p > 0.0)
    );
}
