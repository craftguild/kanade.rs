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
            history: vec![Complex32::default(); taps.len()],
            taps,
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: Complex32, evaluate: bool) -> Complex32 {
        self.history[self.cursor] = sample;
        let mut output = Complex32::default();
        if evaluate {
            let mut index = self.cursor;
            for &tap in &self.taps {
                output += self.history[index] * tap;
                index = if index == 0 {
                    self.taps.len() - 1
                } else {
                    index - 1
                };
            }
        }
        self.cursor = (self.cursor + 1) % self.taps.len();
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
    pub fn new(cutoff: f32, rate: f32) -> Self {
        let taps = lowpass(127, cutoff, rate);
        Self {
            history: vec![[0.0; 2]; taps.len()],
            taps,
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: [f32; 2]) -> [f32; 2] {
        self.history[self.cursor] = sample;
        let mut result = [0.0; 2];
        let mut index = self.cursor;
        for &tap in &self.taps {
            result[0] += self.history[index][0] * tap;
            result[1] += self.history[index][1] * tap;
            index = if index == 0 {
                self.taps.len() - 1
            } else {
                index - 1
            };
        }
        self.cursor = (self.cursor + 1) % self.taps.len();
        result
    }
}
