use super::{Diffraction, Refraction, Shadowing, curve::Curve, delay::Delay};
use num_complex::Complex32;
use std::f64::consts::TAU;

/// ITU-R P.526-15 section 4.1, single knife-edge excess-loss approximation.
pub fn knife_edge_loss_db(v: f64) -> f64 {
    if v <= -0.78 {
        0.0
    } else {
        let a = v - 0.1;
        6.9 + 20.0 * (a.hypot(1.0) + a).log10()
    }
}
pub(super) fn diffraction(
    input: &[Complex32],
    rate: u32,
    x: &Diffraction,
    seed: u64,
) -> Vec<Complex32> {
    let curve = Curve::new(
        x.fresnel_v,
        x.variation_v,
        x.interval,
        input.len() as f64 / f64::from(rate),
        seed,
    );
    input
        .iter()
        .enumerate()
        .map(|(n, sample)| {
            *sample
                * 10f64.powf(-knife_edge_loss_db(curve.at(n as f64 / f64::from(rate))) / 20.0)
                    as f32
        })
        .collect()
}
pub(super) fn refraction(
    input: &[Complex32],
    rate: u32,
    x: &Refraction,
    seed: u64,
) -> Vec<Complex32> {
    let curve = Curve::new(
        x.delay_us,
        x.variation_us,
        x.interval,
        input.len() as f64 / f64::from(rate),
        seed,
    );
    let delay = Delay::new(input, rate);
    let initial = curve.at(0.0);
    input
        .iter()
        .enumerate()
        .map(|(n, _)| {
            let microseconds = curve.at(n as f64 / f64::from(rate));
            let phase = (-TAU * (x.carrier_hz * 1e-6) * (microseconds - initial)).rem_euclid(TAU);
            delay.at(n, microseconds) * Complex32::new(phase.cos() as f32, phase.sin() as f32)
        })
        .collect()
}
pub(super) fn shadowing(
    input: &[Complex32],
    rate: u32,
    x: &Shadowing,
    seed: u64,
) -> Vec<Complex32> {
    let curve = Curve::new(
        x.loss_db,
        x.variation_db,
        x.interval,
        input.len() as f64 / f64::from(rate),
        seed,
    );
    input
        .iter()
        .enumerate()
        .map(|(n, sample)| {
            *sample * 10f64.powf(-curve.at(n as f64 / f64::from(rate)) / 20.0) as f32
        })
        .collect()
}
