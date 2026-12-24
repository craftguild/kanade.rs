use nr_core::{
    Frame, OriginalIq, Pipeline, Signal, SignalObservations, SpectralFrame, SpectralMode, Stamp,
};
use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::{f32::consts::TAU, sync::Arc};

#[derive(Clone, Copy)]
pub enum Band {
    All,
    Below(f32),
    Above(f32),
}

pub struct Stft {
    pipeline: Pipeline,
    mode: SpectralMode,
    band: Band,
    rate: f32,
    size: usize,
    hop: usize,
    history: Vec<f32>,
    overlap: Vec<f32>,
    window: Vec<f32>,
    bins: Vec<Complex32>,
    scratch: Vec<Complex32>,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    powers: Vec<f32>,
    current_powers: Vec<f32>,
    noise: Vec<f32>,
    reference: Vec<f32>,
    presence: Vec<f32>,
    shape: Vec<f32>,
    targets: Vec<f32>,
    cursor: usize,
    pending: usize,
}

impl Stft {
    pub fn new(rate: f32, size: usize, mode: SpectralMode, band: Band, pipeline: Pipeline) -> Self {
        assert!(rate.is_finite() && rate > 0.0 && size >= 8 && size.is_power_of_two());
        let hop = size / 4;
        if let Some(geometry) = pipeline.geometry() {
            assert_eq!(
                geometry,
                nr_core::Geometry::spectral(rate, size, hop),
                "STFT and method geometry differ"
            );
        }
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = vec![
            Complex32::default();
            forward
                .get_inplace_scratch_len()
                .max(inverse.get_inplace_scratch_len())
        ];
        let count = size / 2 + 1;
        Self {
            pipeline,
            mode,
            band,
            rate,
            size,
            hop,
            history: vec![0.0; size],
            overlap: vec![0.0; size],
            window: (0..size)
                .map(|n| (0.5 - 0.5 * (TAU * n as f32 / size as f32).cos()).sqrt())
                .collect(),
            bins: vec![Complex32::default(); size],
            scratch,
            forward,
            inverse,
            powers: vec![0.0; count],
            current_powers: vec![0.0; count],
            noise: vec![0.0; count],
            reference: vec![0.0; count],
            presence: vec![0.0; count],
            shape: vec![0.0; count],
            targets: vec![1.0; count],
            cursor: 0,
            pending: 0,
        }
    }

    pub fn delay_samples(&self) -> usize {
        self.size
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    pub fn push(
        &mut self,
        sample: f32,
        original: OriginalIq<'_>,
        stamp: Stamp,
        observations: &mut SignalObservations,
    ) -> f32 {
        let output = self.overlap[self.cursor];
        self.overlap[self.cursor] = 0.0;
        self.history[self.cursor] = sample;
        self.cursor = (self.cursor + 1) % self.size;
        self.pending += 1;
        if self.pending == self.hop {
            self.pending = 0;
            self.filter(original, stamp, observations);
        }
        output
    }

    fn filter(
        &mut self,
        original: OriginalIq<'_>,
        stamp: Stamp,
        observations: &mut SignalObservations,
    ) {
        for (n, bin) in self.bins.iter_mut().enumerate() {
            *bin = Complex32::new(
                self.history[(self.cursor + n) % self.size] * self.window[n],
                0.0,
            );
        }
        self.forward
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        self.targets.fill(1.0);
        self.pipeline
            .process(&mut Frame {
                original,
                stamp,
                signal: Signal::Spectrum(SpectralFrame {
                    bins: &mut self.bins,
                    powers: &mut self.powers,
                    current_powers: &mut self.current_powers,
                    noise: &mut self.noise,
                    reference: &mut self.reference,
                    presence: &mut self.presence,
                    shape: &mut self.shape,
                    targets: &mut self.targets,
                    hop: self.hop,
                    mode: self.mode,
                }),
                observations,
            })
            .expect("Spectral composition was validated at construction");
        for bin in 0..self.targets.len() {
            let hz = bin as f32 * self.rate / self.size as f32;
            let selected = match self.band {
                Band::All => true,
                Band::Below(cutoff) => hz < cutoff,
                Band::Above(cutoff) => hz >= cutoff,
            };
            if !selected {
                self.bins[bin] = Complex32::default();
                if bin > 0 && bin < self.size / 2 {
                    self.bins[self.size - bin] = Complex32::default();
                }
            }
        }
        self.inverse
            .process_with_scratch(&mut self.bins, &mut self.scratch);
        for (n, value) in self.bins.iter().enumerate() {
            self.overlap[(self.cursor + n) % self.size] +=
                value.re * self.window[n] / (2 * self.size) as f32;
        }
    }

    pub fn reset(&mut self) {
        self.pipeline.reset();
        self.history.fill(0.0);
        self.overlap.fill(0.0);
        self.powers.fill(0.0);
        self.current_powers.fill(0.0);
        self.noise.fill(0.0);
        self.reference.fill(0.0);
        self.presence.fill(0.0);
        self.cursor = 0;
        self.pending = 0;
    }
}
