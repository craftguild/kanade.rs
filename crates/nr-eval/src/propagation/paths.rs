use super::{Reflection, Scattering, delay::Delay};
use crate::noise::Random;
use num_complex::Complex32;
use std::f64::consts::TAU;

pub(super) fn reflection(input: &[Complex32], rate: u32, x: &Reflection) -> Vec<Complex32> {
    let delay = Delay::new(input, rate);
    let amplitude = 10f64.powf(x.level_db / 20.0) as f32;
    input
        .iter()
        .enumerate()
        .map(|(n, sample)| {
            let phase = (x.phase_deg.rem_euclid(360.0).to_radians()
                + TAU * x.doppler_hz * n as f64 / f64::from(rate))
            .rem_euclid(TAU);
            let gain = Complex32::new(phase.cos() as f32, phase.sin() as f32) * amplitude;
            *sample + delay.at(n, x.delay_us) * gain
        })
        .collect()
}
pub(super) fn scattering(
    input: &[Complex32],
    rate: u32,
    x: &Scattering,
    seed: u64,
) -> Vec<Complex32> {
    let mut random = Random::new(seed);
    let paths: Vec<_> = (0..x.paths)
        .map(|_| {
            (
                random.uniform() * x.delay_spread_us,
                random.uniform() * TAU,
                x.doppler_hz * (random.uniform() * TAU).cos(),
            )
        })
        .collect();
    let amplitude = (10f64.powf(x.level_db / 10.0) / x.paths as f64).sqrt() as f32;
    let delay = Delay::new(input, rate);
    input
        .iter()
        .enumerate()
        .map(|(n, sample)| {
            paths
                .iter()
                .fold(*sample, |sum, (microseconds, initial, hz)| {
                    let phase = (initial + TAU * hz * n as f64 / f64::from(rate)).rem_euclid(TAU);
                    let gain = Complex32::new(phase.cos() as f32, phase.sin() as f32) * amplitude;
                    sum + delay.at(n, *microseconds) * gain
                })
        })
        .collect()
}
