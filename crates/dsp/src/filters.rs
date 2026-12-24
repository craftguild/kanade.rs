use num_complex::Complex32;
use std::f32::consts::PI;

pub fn lowpass(taps: usize, cutoff: f32, rate: f32) -> Vec<f32> {
    let middle = (taps - 1) as f32 / 2.0;
    let fc = cutoff / rate;
    let mut coefficients: Vec<_> = (0..taps)
        .map(|n| {
            let x = n as f32 - middle;
            let sinc = if x.abs() < 1e-5 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * x).sin() / (PI * x)
            };
            let window = 0.42 - 0.5 * (2.0 * PI * n as f32 / (taps - 1) as f32).cos()
                + 0.08 * (4.0 * PI * n as f32 / (taps - 1) as f32).cos();
            sinc * window
        })
        .collect();
    let sum: f32 = coefficients.iter().sum();
    coefficients.iter_mut().for_each(|x| *x /= sum);
    coefficients
}

pub struct ComplexFir {
    taps: Vec<f32>,
    history: Vec<Complex32>,
    cursor: usize,
}

impl ComplexFir {
    pub fn new(taps: Vec<f32>) -> Self {
        Self {
            history: vec![Complex32::default(); taps.len() * 2],
            taps,
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: Complex32, evaluate: bool) -> Complex32 {
        self.history[self.cursor] = sample;
        self.history[self.cursor + self.taps.len()] = sample;
        let mut output = Complex32::default();
        if evaluate {
            // Mirrored history preserves tap order in one contiguous read.
            let history = &self.history[self.cursor + 1..self.cursor + 1 + self.taps.len()];
            for (&tap, &sample) in self.taps.iter().zip(history.iter().rev()) {
                output += sample * tap;
            }
        }
        self.cursor += 1;
        if self.cursor == self.taps.len() {
            self.cursor = 0;
        }
        output
    }
}

pub struct Decimator {
    stages: Vec<(ComplexFir, bool)>,
    pub rate: f32,
}

impl Decimator {
    pub fn new(mut rate: f32, target: f32) -> Self {
        let mut stages = Vec::new();
        while rate / 2.0 >= target {
            stages.push((ComplexFir::new(lowpass(31, rate * 0.225, rate)), false));
            rate /= 2.0;
        }
        Self { stages, rate }
    }
    pub fn push(&mut self, mut sample: Complex32) -> Option<Complex32> {
        for (filter, phase) in &mut self.stages {
            *phase = !*phase;
            sample = filter.push(sample, *phase);
            if !*phase {
                return None;
            }
        }
        Some(sample)
    }
}

pub struct StereoFir {
    taps: Vec<f32>,
    history: Vec<[f32; 2]>,
    cursor: usize,
}

impl StereoFir {
    pub(crate) fn taps(&self) -> &[f32] {
        &self.taps
    }
    pub fn new(cutoff: f32, rate: f32) -> Self {
        let taps = lowpass(127, cutoff, rate);
        Self {
            history: vec![[0.0; 2]; taps.len() * 2],
            taps,
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: [f32; 2]) -> [f32; 2] {
        self.history[self.cursor] = sample;
        self.history[self.cursor + self.taps.len()] = sample;
        let history = &self.history[self.cursor + 1..self.cursor + 1 + self.taps.len()];
        let mut result = [0.0; 2];
        for (&tap, sample) in self.taps.iter().zip(history.iter().rev()) {
            result[0] += sample[0] * tap;
            result[1] += sample[1] * tap;
        }
        self.cursor += 1;
        if self.cursor == self.taps.len() {
            self.cursor = 0;
        }
        result
    }
}

#[cfg(test)]
mod tests;
