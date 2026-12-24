use nr_core::*;
use nr_impulse::ImpulseBlanker;
use num_complex::Complex32;

fn process(pipeline: &mut Pipeline, samples: &mut [Complex32]) {
    pipeline
        .process(&mut Frame {
            original: OriginalIq {
                bytes: &[128, 128],
                rate: 1_024_000.0,
                first_sample: 0,
            },
            stamp: Stamp {
                epoch: 0,
                end_sample: samples.len() as u64,
                rate: 32_000.0,
                delay_samples: 0,
            },
            signal: Signal::Complex(samples),
            observations: &mut SignalObservations::default(),
        })
        .unwrap();
}

#[test]
fn impulse_rejection_preserves_program_and_reset_forgets_old_samples() {
    let mut pipeline =
        Pipeline::new(Domain::Complex, 0, vec![Box::<ImpulseBlanker>::default()]).unwrap();
    let signal = Complex32::new(0.2, 0.1);
    let impulse = Complex32::new(5.0, -6.0);
    let mut samples = vec![signal; 200];
    samples.extend([impulse, signal]);
    process(&mut pipeline, &mut samples);
    assert!(samples.iter().all(|sample| *sample == signal));
    pipeline.reset();
    let mut samples = [impulse];
    process(&mut pipeline, &mut samples);
    assert_eq!(samples[0], Complex32::default());
}

#[test]
fn sustained_program_after_quiet_is_not_latched_as_an_impulse() {
    let mut pipeline =
        Pipeline::new(Domain::Complex, 0, vec![Box::<ImpulseBlanker>::default()]).unwrap();
    let mut quiet = vec![Complex32::new(0.001, 0.001); 8000];
    process(&mut pipeline, &mut quiet);
    let wanted = Complex32::new(0.2, 0.1);
    let mut program = vec![wanted; 1000];
    process(&mut pipeline, &mut program);
    assert!(program[8..].iter().all(|x| *x == wanted));
    let mut impulse = [Complex32::new(8.0, 8.0), wanted];
    process(&mut pipeline, &mut impulse);
    assert_eq!(impulse, [wanted; 2]);
}
