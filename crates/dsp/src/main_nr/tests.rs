use super::*;
use crate::{audio::Audio, filters::lowpass};
use num_complex::Complex32;
use std::f32::consts::TAU;

fn context(position: u64) -> AudioNrContext {
    AudioNrContext {
        source: Stamp {
            epoch: 2,
            end_sample: position,
            rate: 48_000.0,
            delay_samples: 0,
        },
        ..Default::default()
    }
}
fn original() -> OriginalIq<'static> {
    OriginalIq {
        bytes: &[],
        rate: 48_000.0,
        first_sample: 0,
    }
}

#[test]
fn difference_mute_and_context_follow_exact_main_delay() {
    let mut nr = MainNr::new(48_000.0, 48_000.0, 15_000.0, &[1.0], 1.0, [0.0, 1.0], false);
    let size = 1024;
    for n in 0..6000u64 {
        let side = (n as f32 * 0.071).sin() * 0.05;
        let (pcm, mute) = nr.push([side, -side], n % 17 == 0, context(n + 1), original());
        if n < size {
            assert_eq!(pcm, [0.0; 2]);
            assert!(mute);
        } else {
            let expected = ((n - size) as f32 * 0.071).sin() * 0.05;
            assert_eq!(pcm, [expected, -expected]);
            assert_eq!(mute, (n - size) % 17 == 0);
            assert_eq!(nr.context.unwrap().source.end_sample, n - size + 1);
        }
    }
    assert!(nr.ready());
}

#[test]
fn audio_windows_follow_rate_and_power_of_two_boundaries() {
    for (rate, size) in [
        (32_000.0, 512),
        (48_000.0, 1024),
        (64_000.0, 1024),
        (64_001.0, 2048),
        (96_000.0, 2048),
        (192_000.0, 4096),
    ] {
        let nr = MainNr::new(rate, rate, 15_000.0, &[1.0], 1.0, [0.0, 1.0], false);
        assert_eq!(nr.delayed.len(), size);
        assert_eq!(nr.delay_seconds(), size as f64 / f64::from(rate));
    }
}

#[test]
fn warmup_reconstructs_main_at_unity_before_gain_application() {
    let mut nr = MainNr::new(48_000.0, 48_000.0, 15_000.0, &[1.0], 1.0, [0.0, 1.0], false);
    for n in 0..4800u64 {
        let sample = (TAU * 1000.0 * n as f32 / 48_000.0).sin() * 0.1;
        let (pcm, _) = nr.push([sample; 2], false, context(n + 1), original());
        if n >= 1024 {
            let expected = (TAU * 1000.0 * (n - 1024) as f32 / 48_000.0).sin() * 0.1;
            assert!((pcm[0] - expected).abs() < 1e-6);
            assert_eq!(pcm[0], pcm[1]);
        }
    }
}

#[test]
fn modeled_difference_noise_matches_filtered_resampled_audio_power() {
    for (source, destination, emphasis) in [
        (300_000.0, 48_000.0, 0.0),
        (300_000.0, 48_000.0, 50.0),
        (256_000.0, 32_000.0, 75.0),
        (500_000.0, 96_000.0, 50.0),
        (300_000.0, 192_000.0, 75.0),
    ] {
        let mut audio = Audio::new(source, destination, 15_000.0, emphasis, false).with_filters(
            destination,
            250.0,
            12_000.0,
        );
        let alpha = if emphasis == 0.0 {
            1.0
        } else {
            1.0 - (-1.0 / (source * emphasis * 1e-6)).exp()
        };
        let size = ((destination * 0.016).ceil() as usize).next_power_of_two();
        let response = AudioPrior::new(
            source,
            destination,
            size,
            &lowpass(127, 15_000.0, source),
            alpha,
            [
                1.0 - (-TAU * 250.0 / destination).exp(),
                1.0 - (-TAU * 12_000.0 / destination).exp(),
            ],
        );
        let (mut state, mut previous) = (7u64, 0.0);
        let mut pcm = Vec::new();
        // Uniform innovations have variance 1/12; differencing supplies the
        // same 4 sin² response used by the discriminator model.
        for n in 0..source as u64 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let innovation = (state >> 40) as f32 / 16777216.0 - 0.5;
            let sample = (innovation - previous) * 0.02;
            previous = innovation;
            audio.push(
                ([sample; 2], [0.0; 2]),
                false,
                original(),
                Stamp {
                    epoch: 2,
                    end_sample: n + 1,
                    rate: source,
                    delay_samples: 0,
                },
                SignalObservations::default(),
                &mut pcm,
            );
        }
        let samples: Vec<_> = pcm
            .chunks_exact(2)
            .skip((destination * 0.2) as usize)
            .map(|p| p[0])
            .collect();
        let fft = rustfft::FftPlanner::new().plan_fft_forward(size);
        let low = (1000.0 * size as f32 / destination).ceil() as usize;
        let high = (11_000.0 * size as f32 / destination).floor() as usize;
        let mut observed = 0.0;
        let mut frames = 0;
        for start in (0..samples.len() - size).step_by(size / 2) {
            let mut bins: Vec<_> = samples[start..start + size]
                .iter()
                .enumerate()
                .map(|(n, &x)| {
                    Complex32::new(
                        x * (0.5 - 0.5 * (TAU * n as f32 / size as f32).cos()).sqrt(),
                        0.0,
                    )
                })
                .collect();
            fft.process(&mut bins);
            observed += bins[low..=high]
                .iter()
                .map(Complex32::norm_sqr)
                .sum::<f32>();
            frames += 1;
        }
        let slope = 2.0 * (0.02f32.powi(2) / 12.0) / source;
        let predicted: f32 = response.weights[low..=high]
            .iter()
            .map(|w| w[0] * slope)
            .sum();
        let ratio = observed / frames as f32 / predicted;
        assert!(
            (0.85..1.15).contains(&ratio),
            "source {source}, output {destination}, emphasis {emphasis}: power ratio {ratio}"
        );
    }
}
