use nr_core::*;
use num_complex::Complex32;

struct Affine {
    multiplier: f32,
    offset: f32,
    spec: Specification,
}
impl Stage for Affine {
    fn specification(&self) -> Specification {
        self.spec
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        assert_eq!(frame.original.bytes, &[19, 201, 33, 99]);
        assert_eq!(frame.original.first_sample, 1024);
        if let Signal::Complex(samples) = &mut frame.signal {
            for sample in samples.iter_mut() {
                *sample = *sample * self.multiplier + self.offset;
            }
        }
    }
    fn reset(&mut self) {}
}
fn stage(
    multiplier: f32,
    offset: f32,
    requires: u8,
    provides: u8,
    invalidates: u8,
) -> Box<dyn Stage> {
    Box::new(Affine {
        multiplier,
        offset,
        spec: Specification {
            id: "affine",
            domain: Domain::Complex,
            requires,
            provides,
            invalidates,
        },
    })
}

#[test]
fn stages_transform_the_previous_output_in_declared_order_with_original_iq() {
    for (stages, expected) in [
        (
            vec![stage(2.0, 0.0, 0, 0, 0), stage(1.0, 3.0, 0, 0, 0)],
            5.0,
        ),
        (
            vec![stage(1.0, 3.0, 0, 0, 0), stage(2.0, 0.0, 0, 0, 0)],
            8.0,
        ),
    ] {
        let bytes = [19, 201, 33, 99];
        let mut samples = [Complex32::new(1.0, 0.0)];
        let mut observations = SignalObservations::default();
        let mut pipeline = Pipeline::new(Domain::Complex, 0, stages).unwrap();
        pipeline
            .process(&mut Frame {
                original: OriginalIq {
                    bytes: &bytes,
                    rate: 2_048_000.0,
                    first_sample: 1024,
                },
                stamp: Stamp {
                    epoch: 7,
                    end_sample: 128,
                    rate: 256_000.0,
                    delay_samples: 0,
                },
                signal: Signal::Complex(&mut samples),
                observations: &mut observations,
            })
            .unwrap();
        assert_eq!(samples[0].re, expected);
        assert_eq!(bytes, [19, 201, 33, 99]);
    }
}

#[test]
fn missing_or_invalidated_data_and_wrong_domains_are_rejected_before_processing() {
    assert!(matches!(
        Pipeline::new(Domain::Complex, 0, vec![stage(1.0, 0.0, NOISE, 0, 0)]),
        Err(PipelineError::Missing("affine"))
    ));
    assert!(matches!(
        Pipeline::new(
            Domain::Complex,
            0,
            vec![
                stage(1.0, 0.0, 0, NOISE, 0),
                stage(1.0, 0.0, 0, 0, NOISE),
                stage(1.0, 0.0, NOISE, 0, 0)
            ]
        ),
        Err(PipelineError::Missing("affine"))
    ));
    assert!(
        Pipeline::new(
            Domain::Complex,
            0,
            vec![stage(1.0, 0.0, 0, NOISE, 0), stage(1.0, 0.0, NOISE, 0, 0)]
        )
        .is_ok()
    );
    assert!(matches!(
        Pipeline::new(Domain::Spectrum, 0, vec![stage(1.0, 0.0, 0, 0, 0)]),
        Err(PipelineError::Domain("affine"))
    ));
    let mut pipeline = Pipeline::new(Domain::Complex, 0, vec![]).unwrap();
    let mut samples = [0.0];
    assert_eq!(
        pipeline.process(&mut Frame {
            original: OriginalIq {
                bytes: &[],
                rate: 1.0,
                first_sample: 0
            },
            stamp: Stamp::default(),
            signal: Signal::Multiplex(&mut samples),
            observations: &mut SignalObservations::default()
        }),
        Err(PipelineError::Domain("input"))
    );
}
