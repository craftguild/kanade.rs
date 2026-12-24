use crate::{Result, audio::Audio, invalid, resample::Kernel};
use rustfft::{FftPlanner, num_complex::Complex64};
use serde::Serialize;
use std::{
    f64::consts::{PI, TAU},
    ops::Range,
};

#[derive(Clone, Debug, Serialize)]
pub struct Alignment {
    pub delay_samples: f64,
    pub correlation: f64,
    pub method: String,
}
pub(crate) fn align(
    reference: &Audio,
    observed: &Audio,
    active: Range<usize>,
    delay_ms: Option<f64>,
) -> Result<(Audio, Alignment)> {
    let alignment = if let Some(ms) = delay_ms {
        if !ms.is_finite() {
            return Err(invalid("Finite delay required").into());
        }
        Alignment {
            delay_samples: ms * f64::from(reference.sample_rate) / 1000.0,
            correlation: 0.0,
            method: "specified".into(),
        }
    } else {
        estimate(reference, observed, active.clone())
    };
    let delay = alignment.delay_samples;
    if active.start as f64 + delay < 0.0 || active.end as f64 + delay > observed.frames() as f64 {
        return Err(invalid("Processed audio does not cover the aligned active interval").into());
    }
    let kernel = Kernel::new(observed.sample_rate, reference.sample_rate);
    let mut samples = Vec::with_capacity(reference.frames() * usize::from(observed.channels));
    for n in 0..reference.frames() {
        let position = n as f64 + delay;
        let values = if (position - position.round()).abs() < 1e-7 {
            let index = position.round() as isize;
            if index >= 0 && (index as usize) < observed.frames() {
                observed.frame(index as usize)
            } else {
                [0.0; 2]
            }
        } else {
            kernel.audio(observed, position)
        };
        samples.extend(
            values[..usize::from(observed.channels)]
                .iter()
                .map(|x| *x as f32),
        );
    }
    Ok((
        Audio {
            samples,
            sample_rate: reference.sample_rate,
            channels: observed.channels,
        },
        alignment,
    ))
}
fn estimate(reference: &Audio, observed: &Audio, active: Range<usize>) -> Alignment {
    let mut powers = [0.0; 2];
    for n in active.clone() {
        let frame = reference.frame(n);
        powers[0] += (frame[0] + frame[1]).powi(2);
        powers[1] += (frame[0] - frame[1]).powi(2);
    }
    let side = powers[1] > powers[0];
    let value = |frame: [f64; 2]| {
        if side {
            (frame[0] - frame[1]) * 0.5
        } else {
            (frame[0] + frame[1]) * 0.5
        }
    };
    let size = (reference.frames() + observed.frames()).next_power_of_two();
    let mut x = vec![Complex64::default(); size];
    let mut y = x.clone();
    let mut reference_power = 0.0;
    for n in active.clone() {
        let v = value(reference.frame(n));
        x[n].re = v;
        reference_power += v * v;
    }
    let mut prefix = vec![0.0; observed.frames() + 1];
    for n in 0..observed.frames() {
        let v = value(observed.frame(n));
        y[n].re = v;
        prefix[n + 1] = prefix[n] + v * v;
    }
    let mut planner = FftPlanner::new();
    let forward = planner.plan_fft_forward(size);
    forward.process(&mut x);
    forward.process(&mut y);
    for (a, b) in x.iter().zip(&mut y) {
        *b *= a.conj();
    }
    planner.plan_fft_inverse(size).process(&mut y);
    let limit = (reference.sample_rate / 2) as isize;
    let mut best = (0isize, 0.0f64);
    for lag in -limit..=limit {
        let first = active.start as isize + lag;
        let last = active.end as isize + lag;
        if first < 0 || last > observed.frames() as isize {
            continue;
        }
        let denominator =
            (reference_power * (prefix[last as usize] - prefix[first as usize])).sqrt();
        let score = if denominator > 1e-20 {
            (y[lag.rem_euclid(size as isize) as usize].re / size as f64 / denominator).abs()
        } else {
            0.0
        };
        if score > best.1 + 1e-7 || ((score - best.1).abs() <= 1e-7 && lag.abs() < best.0.abs()) {
            best = (lag, score);
        }
    }
    if best.1 < 0.1 {
        return Alignment {
            delay_samples: 0.0,
            correlation: best.1,
            method: "unidentifiable; zero delay used".into(),
        };
    }
    let mut left = best.0 as f64 - 0.65;
    let mut right = best.0 as f64 + 0.65;
    for _ in 0..28 {
        let a = (2.0 * left + right) / 3.0;
        let b = (left + 2.0 * right) / 3.0;
        if interpolate(&y, a).abs() > interpolate(&y, b).abs() {
            right = b;
        } else {
            left = a;
        }
    }
    let refined = (left + right) * 0.5;
    let delay_samples = if (refined - refined.round()).abs() < 0.001 {
        refined.round()
    } else {
        refined
    };
    Alignment {
        delay_samples,
        correlation: best.1.min(1.0),
        method: "common-channel cross-correlation".into(),
    }
}
fn interpolate(values: &[Complex64], position: f64) -> f64 {
    let center = position.floor() as isize;
    let mut result = 0.0;
    for k in -31..=32 {
        let index = center + k;
        let x = position - index as f64;
        let sinc = if x.abs() < 1e-12 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        };
        let window = 0.42 + 0.5 * (PI * x / 32.0).cos() + 0.08 * (TAU * x / 32.0).cos();
        result += values[index.rem_euclid(values.len() as isize) as usize].re * sinc * window;
    }
    result
}
