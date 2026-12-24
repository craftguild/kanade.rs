use nr_core::*;
use nr_spectral::{Band, PilotStage, Stft};
use std::f32::consts::TAU;

#[test]
fn overlap_add_preserves_a_waveform_with_its_declared_delay_and_reset() {
    let mut filter = Stft::new(
        32_000.0,
        512,
        SpectralMode::Narrow,
        Band::All,
        Pipeline::new(Domain::Spectrum, 0, vec![]).unwrap(),
    );
    let input: Vec<_> = (0..4096)
        .map(|n| 0.3 * (TAU * 1234.5 * n as f32 / 32_000.0).sin())
        .collect();
    let mut observations = SignalObservations::default();
    let mut result = Vec::new();
    for (n, sample) in input.iter().enumerate() {
        result.push(filter.push(
            *sample,
            OriginalIq {
                bytes: &[33, 88],
                rate: 32_000.0,
                first_sample: n as u64,
            },
            Stamp {
                rate: 32_000.0,
                end_sample: n as u64 + 1,
                epoch: 3,
                delay_samples: 0,
            },
            &mut observations,
        ));
    }
    for n in 512..result.len() {
        assert!((result[n] - input[n - 512]).abs() < 2e-6);
    }
    filter.reset();
    assert_eq!(
        filter.push(
            0.0,
            OriginalIq {
                bytes: &[0, 0],
                rate: 32_000.0,
                first_sample: 0
            },
            Stamp {
                rate: 32_000.0,
                end_sample: 1,
                epoch: 4,
                delay_samples: 0
            },
            &mut observations
        ),
        0.0
    );
}

#[test]
fn pilot_state_is_identical_for_whole_and_arbitrarily_split_frames() {
    let rate = 256_000.0;
    let input: Vec<_> = (0..128_000)
        .map(|n| 0.1 * (TAU * 19_000.0 * n as f32 / rate).cos())
        .collect();
    let mut reference = None;
    for chunk in [input.len(), 93, 1] {
        let mut pipeline =
            Pipeline::new(Domain::Multiplex, 0, vec![Box::new(PilotStage::new(rate))]).unwrap();
        let mut observations = SignalObservations::default();
        let mut end = 0;
        for samples in input.chunks(chunk) {
            let mut samples = samples.to_vec();
            end += samples.len() as u64;
            pipeline
                .process(&mut Frame {
                    original: OriginalIq {
                        bytes: &[128, 128],
                        rate,
                        first_sample: 0,
                    },
                    stamp: Stamp {
                        end_sample: end,
                        rate,
                        epoch: 0,
                        delay_samples: 0,
                    },
                    signal: Signal::Multiplex(&mut samples),
                    observations: &mut observations,
                })
                .unwrap();
        }
        assert!(observations.pilot.unwrap().locked);
        if let Some(reference) = reference {
            assert_eq!(observations, reference);
        } else {
            reference = Some(observations);
        }
        pipeline.reset();
        let mut sample = [0.0];
        pipeline
            .process(&mut Frame {
                original: OriginalIq {
                    bytes: &[128, 128],
                    rate,
                    first_sample: 0,
                },
                stamp: Stamp {
                    end_sample: 1,
                    rate,
                    epoch: 1,
                    delay_samples: 0,
                },
                signal: Signal::Multiplex(&mut sample),
                observations: &mut observations,
            })
            .unwrap();
        assert!(!observations.pilot.unwrap().locked);
    }
}
