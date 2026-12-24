use crate::audio::Audio;
use num_complex::Complex32;
use std::f64::consts::{PI, TAU};
const HALF: isize = 32;
const PHASES: usize = 1024;

/// Blackman-windowed sinc. Zero extension and a common kernel preserve L/R timing.
pub(crate) struct Kernel {
    weights: Vec<[f64; 64]>,
}
impl Kernel {
    pub fn new(source: u32, destination: u32) -> Self {
        let cutoff = 0.45 * (f64::from(destination) / f64::from(source)).min(1.0);
        let weights = (0..PHASES)
            .map(|phase| {
                let fraction = phase as f64 / PHASES as f64;
                let mut values = std::array::from_fn(|k| {
                    let x = k as f64 - (HALF - 1) as f64 - fraction;
                    let sinc = if x.abs() < 1e-12 {
                        2.0 * cutoff
                    } else {
                        (TAU * cutoff * x).sin() / (PI * x)
                    };
                    let window = if x.abs() >= HALF as f64 {
                        0.0
                    } else {
                        0.42 + 0.5 * (PI * x / HALF as f64).cos()
                            + 0.08 * (TAU * x / HALF as f64).cos()
                    };
                    sinc * window
                });
                let sum = values.iter().sum::<f64>();
                values.iter_mut().for_each(|x| *x /= sum);
                values
            })
            .collect();
        Self { weights }
    }
    fn parts(&self, position: f64) -> (isize, &[f64; 64]) {
        let base = position.floor();
        let phase = ((position - base) * PHASES as f64).floor() as usize;
        (
            base as isize - HALF + 1,
            &self.weights[phase.min(PHASES - 1)],
        )
    }
    pub fn complex(&self, input: &[Complex32], position: f64) -> Complex32 {
        let (start, weights) = self.parts(position);
        let mut output = num_complex::Complex64::default();
        let skip = start.saturating_neg().clamp(0, weights.len() as isize) as usize;
        let first = (start.max(0) as usize).min(input.len());
        let count = (input.len() - first).min(weights.len() - skip);
        for (value, weight) in input[first..first + count]
            .iter()
            .zip(&weights[skip..skip + count])
        {
            output +=
                num_complex::Complex64::new(f64::from(value.re), f64::from(value.im)) * weight;
        }
        Complex32::new(output.re as f32, output.im as f32)
    }
    pub fn audio(&self, input: &Audio, position: f64) -> [f64; 2] {
        let (start, weights) = self.parts(position);
        let mut output = [0.0; 2];
        for (k, weight) in weights.iter().enumerate() {
            let index = start + k as isize;
            if index >= 0 && (index as usize) < input.frames() {
                let frame = input.frame(index as usize);
                for c in 0..2 {
                    output[c] += frame[c] * weight;
                }
            }
        }
        output
    }
}

#[cfg(test)]
mod tests;
