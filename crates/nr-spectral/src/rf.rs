use nr_core::{
    Domain, EPSILON, Frame, SidebandDomain, SidebandObservation, Signal, Specification, Stage,
};
use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::{f32::consts::TAU, sync::Arc};

/// Domain-qualified raw RF evidence, without FM pilot or stereo assumptions.
pub struct RfObserver {
    samples: Vec<Complex32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    cursor: usize,
    limit: usize,
    rate: f32,
}

impl RfObserver {
    pub fn new(rate: f32, passband_hz: f32) -> Self {
        const SIZE: usize = 512;
        let fft = FftPlanner::new().plan_fft_forward(SIZE);
        Self {
            samples: vec![Complex32::default(); SIZE],
            bins: vec![Complex32::default(); SIZE],
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            window: (0..SIZE)
                .map(|n| (0.5 - 0.5 * (TAU * n as f32 / SIZE as f32).cos()).sqrt())
                .collect(),
            fft,
            cursor: 0,
            limit: (passband_hz.min(rate * 0.45) * SIZE as f32 / rate).floor() as usize,
            rate,
        }
    }
}

impl Stage for RfObserver {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(nr_core::Geometry::stream(self.rate))
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "rf-mirrored-observation",
            domain: Domain::Complex,
            requires: 0,
            provides: 0,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Complex(samples) = &frame.signal else {
            return;
        };
        for sample in samples.iter() {
            frame.observations.input_power = sample.norm_sqr();
            self.samples[self.cursor] = *sample;
            self.cursor += 1;
            if self.cursor != self.samples.len() {
                continue;
            }
            self.cursor = 0;
            if self.limit < 3 {
                continue;
            }
            for ((value, sample), window) in
                self.bins.iter_mut().zip(&self.samples).zip(&self.window)
            {
                *value = *sample * *window;
            }
            self.fft
                .process_with_scratch(&mut self.bins, &mut self.scratch);
            let (mut lower, mut upper, mut cross) = (0.0, 0.0, Complex32::default());
            for bin in 3..=self.limit {
                let l = self.bins[self.bins.len() - bin];
                let u = self.bins[bin];
                lower += l.norm_sqr();
                upper += u.norm_sqr();
                cross += l * u;
            }
            let scale = 2.0 / (self.bins.len() * self.bins.len()) as f32;
            frame.observations.sidebands = Some(SidebandObservation {
                domain: SidebandDomain::RfBaseband,
                offset_band_hz: (
                    3.0 * self.rate / 512.0,
                    self.limit as f32 * self.rate / 512.0,
                ),
                lower_power: lower * scale,
                upper_power: upper * scale,
                coherence_power: (cross.norm_sqr() / (lower * upper).max(EPSILON)).clamp(0.0, 1.0),
            });
        }
    }
    fn reset(&mut self) {
        self.samples.fill(Complex32::default());
        self.cursor = 0;
    }
}
