//! C-QUAM difference attenuation and time alignment before the stereo matrix.
mod spectrum;
use nr_core::{OriginalIq, Stamp};
use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use spectrum::Spectrum;
use std::{f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy, Default)]
pub(crate) struct StereoControl {
    pub blend: f32,
    pub qualified: bool,
    pub active: bool,
}

pub(crate) struct BasebandNr {
    rate: f32,
    size: usize,
    hop: usize,
    cursor: usize,
    pending: usize,
    qualified: bool,
    side_samples: u64,
    difference: Vec<f32>,
    overlap: Vec<f32>,
    delayed: Vec<[f32; 2]>,
    window: Vec<f32>,
    side: Spectrum,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Vec<Complex32>,
}
impl BasebandNr {
    pub fn window_size(rate: f32) -> usize {
        ((rate * 0.016).ceil() as usize).next_power_of_two().max(8)
    }
    pub fn new(rate: f32, limit: f32) -> Self {
        let size = Self::window_size(rate);
        let hop = size / 4;
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = vec![
            Complex32::default();
            forward
                .get_inplace_scratch_len()
                .max(inverse.get_inplace_scratch_len())
        ];
        Self {
            rate,
            size,
            hop,
            cursor: 0,
            pending: 0,
            qualified: false,
            side_samples: 0,
            difference: vec![0.0; size],
            overlap: vec![0.0; size],
            delayed: vec![[0.0; 2]; size],
            window: (0..size)
                .map(|n| (0.5 - 0.5 * (TAU * n as f32 / size as f32).cos()).sqrt())
                .collect(),
            side: Spectrum::new(rate, size, limit),
            forward,
            inverse,
            scratch,
        }
    }
    pub fn delay_seconds(&self) -> f64 {
        self.size as f64 / f64::from(self.rate)
    }
    pub fn side_ready(&self) -> bool {
        self.side_samples as f32 >= self.rate * 0.1
    }
    pub fn push(
        &mut self,
        [sum, difference]: [f32; 2],
        control: StereoControl,
        original: OriginalIq<'_>,
        stamp: Stamp,
    ) -> [f32; 2] {
        if self.qualified && !control.qualified {
            self.side.reset();
            self.side_samples = 0;
        }
        self.qualified = control.qualified;
        if control.qualified {
            self.side_samples += 1;
        }
        let side = self.overlap[self.cursor];
        let [delayed_sum, delayed_blend] = self.delayed[self.cursor];
        self.overlap[self.cursor] = 0.0;
        self.delayed[self.cursor] = [sum, control.blend];
        self.difference[self.cursor] = difference;
        self.cursor = (self.cursor + 1) % self.size;
        self.pending += 1;
        if self.pending == self.hop {
            self.pending = 0;
            self.filter(control.active, original, stamp);
        }
        let side = side * delayed_blend;
        [delayed_sum + side, delayed_sum - side]
    }
    fn filter(&mut self, active: bool, original: OriginalIq<'_>, stamp: Stamp) {
        for (n, bin) in self.side.bins.iter_mut().enumerate() {
            let sample = self.difference[(self.cursor + n) % self.size];
            *bin = Complex32::new(sample * self.window[n], 0.0);
        }
        self.forward
            .process_with_scratch(&mut self.side.bins, &mut self.scratch);
        self.side
            .process(self.qualified, self.side_ready() && active, original, stamp);
        self.inverse
            .process_with_scratch(&mut self.side.bins, &mut self.scratch);
        for (n, value) in self.side.bins.iter().enumerate() {
            let weight = self.window[n] / (2 * self.size) as f32;
            self.overlap[(self.cursor + n) % self.size] += value.re * weight;
        }
    }
}
