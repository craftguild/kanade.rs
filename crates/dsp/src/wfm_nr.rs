//! Streaming WFM difference restoration on pilot-synchronous audio-rate I/Q.
mod estimate;
mod shape;

pub(crate) use shape::MainTreble;

use estimate::Estimator;
use nr_core::AudioNrContext;
use num_complex::Complex32 as Complex;
use rustfft::{Fft, FftPlanner};
use std::{f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy, Default)]
struct AudioSample {
    mid: f32,
    side: f32,
    quadratures: [f32; 2],
    mute: bool,
    context: AudioNrContext,
}

pub(crate) struct SideRestoration {
    rate: f32,
    cursor: usize,
    pending: usize,
    samples: Vec<AudioSample>,
    overlap: Vec<f32>,
    window: Vec<f32>,
    spectra: [Vec<Complex>; 4],
    estimator: Estimator,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Vec<Complex>,
}

impl SideRestoration {
    pub fn new(source: f32, rate: f32, limit: f32, taps: &[f32]) -> Self {
        let size = ((rate * 0.04).ceil() as usize).next_power_of_two();
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = vec![
            Complex::ZERO;
            forward
                .get_inplace_scratch_len()
                .max(inverse.get_inplace_scratch_len())
        ];
        Self {
            rate,
            cursor: 0,
            pending: 0,
            samples: vec![
                AudioSample {
                    mute: true,
                    ..Default::default()
                };
                size
            ],
            overlap: vec![0.0; size],
            window: (0..size)
                .map(|n| (0.5 - 0.5 * (TAU * n as f32 / size as f32).cos()).sqrt())
                .collect(),
            spectra: std::array::from_fn(|_| vec![Complex::ZERO; size]),
            estimator: Estimator::new(source, rate, size, limit, taps),
            forward,
            inverse,
            scratch,
        }
    }

    pub fn delay_seconds(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate)
    }

    pub fn push(
        &mut self,
        [left, right]: [f32; 2],
        quadratures: [f32; 2],
        mute: bool,
        context: AudioNrContext,
    ) -> ([f32; 2], bool, AudioNrContext) {
        let delayed = std::mem::replace(
            &mut self.samples[self.cursor],
            AudioSample {
                mid: (left + right) * 0.5,
                side: (left - right) * 0.5,
                quadratures,
                mute,
                context,
            },
        );
        let side = delayed.side + std::mem::take(&mut self.overlap[self.cursor]);
        self.cursor = (self.cursor + 1) % self.samples.len();
        self.pending += 1;
        if self.pending == self.samples.len() / 4 {
            self.pending = 0;
            self.render_frame();
        }
        (
            [delayed.mid + side, delayed.mid - side],
            delayed.mute,
            delayed.context,
        )
    }

    fn render_frame(&mut self) {
        let size = self.samples.len();
        let (mut locked, mut pilot_power) = (0, 0.0);
        for sample in &self.samples {
            if let Some(pilot) = sample.context.pilot.filter(|p| p.locked) {
                locked += 1;
                pilot_power += pilot.amplitude.powi(2);
            }
        }
        if locked * 100 < size * 95 {
            self.estimator.reset();
            return;
        }
        for (n, &weight) in self.window.iter().enumerate() {
            let sample = self.samples[(self.cursor + n) % size];
            let [i, q] = sample.quadratures;
            for (spectrum, value) in self.spectra.iter_mut().zip([sample.side, i, q, sample.mid]) {
                spectrum[n] = Complex::new(value * weight, 0.0);
            }
        }
        for spectrum in &mut self.spectra {
            self.forward
                .process_with_scratch(spectrum, &mut self.scratch);
        }
        let [output, i, q, mid] = &mut self.spectra;
        if !self
            .estimator
            .correction(output, i, q, mid, pilot_power / locked as f32)
        {
            return;
        }
        self.inverse.process_with_scratch(output, &mut self.scratch);
        for (n, (value, weight)) in output.iter().zip(&self.window).enumerate() {
            self.overlap[(self.cursor + n) % size] += value.re * weight / (2 * size) as f32;
        }
    }
}

#[cfg(test)]
mod tests;
