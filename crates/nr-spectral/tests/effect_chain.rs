use nr_core::*;
use nr_spectral::{GainApplication, PilotStage};
use num_complex::Complex32;

struct Target {
    second: bool,
}
impl Stage for Target {
    fn specification(&self) -> Specification {
        Specification {
            id: "test-target",
            domain: Domain::Spectrum,
            requires: POWER | NOISE,
            provides: TARGETS,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        let gain = if !self.second {
            0.5
        } else if data.bins[4].norm_sqr() < 2.0 && data.noise[4] < 2.0 {
            0.4
        } else {
            0.9
        };
        data.targets.fill(gain);
    }
    fn reset(&mut self) {}
}

#[test]
fn a_second_effect_reads_the_processed_signal_and_corresponding_noise() {
    let rate = 32_000.0;
    let mut pipeline = Pipeline::new(
        Domain::Spectrum,
        POWER | NOISE,
        vec![
            Box::new(Target { second: false }),
            Box::new(GainApplication::new(rate, 64, 16)),
            Box::new(Target { second: true }),
            Box::new(GainApplication::new(rate, 64, 16)),
        ],
    )
    .unwrap();
    let mut bins = vec![Complex32::default(); 64];
    let mut powers = vec![4.0; 33];
    let mut current = powers.clone();
    let mut noise = powers.clone();
    let mut reference = noise.clone();
    let mut presence = vec![0.0; 33];
    let mut shape = presence.clone();
    let mut targets = vec![1.0; 33];
    for n in 0..2000 {
        bins.fill(Complex32::new(2.0, 0.0));
        powers.fill(4.0);
        current.fill(4.0);
        noise.fill(4.0);
        reference.fill(4.0);
        pipeline
            .process(&mut Frame {
                original: OriginalIq {
                    bytes: &[19, 201],
                    rate,
                    first_sample: 0,
                },
                stamp: Stamp {
                    rate,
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
            })
            .unwrap();
    }
    assert!((bins[4].re - 0.4).abs() < 1e-5);
    assert!((noise[4] - 0.16).abs() < 1e-5);
    assert!((powers[4] - 0.16).abs() < 1e-5);
}

#[test]
fn incompatible_stage_rates_are_rejected_during_composition() {
    assert!(matches!(
        Pipeline::new(
            Domain::Multiplex,
            0,
            vec![
                Box::new(PilotStage::new(256_000.0)),
                Box::new(PilotStage::new(300_000.0))
            ]
        ),
        Err(PipelineError::Geometry("raw-fm-pilot"))
    ));
}
