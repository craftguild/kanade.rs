use nr_core::*;
use nr_fm_physics::FmModel;
use num_complex::Complex32;

#[test]
fn stop_band_content_is_not_a_noise_source_and_occupied_references_are_unavailable() {
    const SIZE: usize = 4096;
    const RATE: f32 = 300_000.0;
    let mut random = 0x1234_9876u32;
    let mut bins = vec![Complex32::default(); SIZE];
    for bin in 1..SIZE / 2 {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        bins[bin] =
            Complex32::from_polar(4.0, random as f32 / u32::MAX as f32 * std::f32::consts::TAU);
        bins[SIZE - bin] = bins[bin].conj();
    }
    let mut powers = vec![0.0; SIZE / 2 + 1];
    let mut current = powers.clone();
    let mut noise = powers.clone();
    let mut reference = powers.clone();
    let mut presence = powers.clone();
    let mut shape = powers.clone();
    let mut targets = powers.clone();
    let mut model = FmModel::new(RATE, SIZE, SIZE / 4, SpectralMode::WideMain);
    let mut observations = SignalObservations::default();
    let mut snapshot = None;
    for step in 0..502 {
        if step == 500 {
            for bin in (20_500.0 * SIZE as f32 / RATE).ceil() as usize
                ..=(22_000.0 * SIZE as f32 / RATE).floor() as usize
            {
                bins[bin] *= 1000.0;
                bins[SIZE - bin] = bins[bin].conj();
            }
        }
        model.process(&mut Frame {
            original: OriginalIq {
                bytes: &[128, 128],
                rate: RATE,
                first_sample: 0,
            },
            stamp: Stamp {
                rate: RATE,
                end_sample: (step + 1) * 1024,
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
                hop: SIZE / 4,
                mode: SpectralMode::WideMain,
            }),
            observations: &mut observations,
        });
        let measured = observations.noise_model.unwrap();
        assert!(!measured.occupied);
        assert!(measured.flat > 1.0);
        if step == 499 {
            snapshot = Some(reference[27]);
        }
        if step > 499 {
            assert!((reference[27] / snapshot.unwrap() - 1.0).abs() < 1e-5);
        }
    }
    let before = observations.noise_model.unwrap().flat;
    let carrier = (38_000.0 * SIZE as f32 / RATE).round() as usize;
    for offset in 70..=177 {
        bins[carrier + offset] = Complex32::new(40.0, 0.0);
        bins[carrier - offset] = Complex32::new(40.0, 0.0);
    }
    model.process(&mut Frame {
        original: OriginalIq {
            bytes: &[128, 128],
            rate: RATE,
            first_sample: 0,
        },
        stamp: Stamp {
            rate: RATE,
            end_sample: 503 * 1024,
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
            hop: SIZE / 4,
            mode: SpectralMode::WideMain,
        }),
        observations: &mut observations,
    });
    let unavailable = observations.noise_model.unwrap();
    assert!(unavailable.occupied);
    assert!(
        (unavailable.flat / before - 1.0).abs() < 1e-5,
        "Unavailable must not become zero noise"
    );
}
