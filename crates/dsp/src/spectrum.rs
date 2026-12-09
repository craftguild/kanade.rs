use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::{f32::consts::TAU, sync::Arc};

pub const FFT_SIZE: usize = 4096;

pub struct Spectrum {
    history: Vec<Complex32>,
    cursor: usize,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    normalization: f32,
    scratch: Vec<Complex32>,
}

impl Default for Spectrum {
    fn default() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
        let window: Vec<_> = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / (FFT_SIZE - 1) as f32).cos())
            .collect();
        let normalization = window.iter().sum();
        let scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        Self {
            history: vec![Complex32::default(); FFT_SIZE],
            cursor: 0,
            fft,
            window,
            normalization,
            scratch,
        }
    }
}

impl Spectrum {
    pub fn push(&mut self, sample: Complex32) {
        self.history[self.cursor] = sample;
        self.cursor = (self.cursor + 1) % FFT_SIZE;
    }
    pub fn bins(&mut self) -> Vec<f32> {
        let mut values: Vec<_> = (0..FFT_SIZE)
            .map(|i| self.history[(self.cursor + i) % FFT_SIZE] * self.window[i])
            .collect();
        self.fft
            .process_with_scratch(&mut values, &mut self.scratch);
        (0..FFT_SIZE)
            .map(|i| {
                let magnitude = values[(i + FFT_SIZE / 2) % FFT_SIZE].norm() / self.normalization;
                20.0 * magnitude.max(1e-6).log10()
            })
            .collect()
    }
}
