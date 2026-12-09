use crate::{
    SidebandDomain, SidebandObservation,
    nr_parameters::{NORMALIZATION_FLOOR, observation},
};
use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Raw RF sideband evidence for non-FM filters. This is not a 19 kHz pilot
/// detector or an AM-stereo decoder; each consumer chooses applicable evidence.
pub struct RfObservations {
    history: Vec<Complex32>,
    spectrum: Vec<Complex32>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
    cursor: usize,
    limit: usize,
    scale: f32,
    offset_band_hz: (f32, f32),
}

impl RfObservations {
    pub fn new(rate: f32, passband_hz: f32) -> Self {
        let size = observation::RF_FFT_SAMPLES;
        let fft = FftPlanner::new().plan_fft_forward(size);
        let window: Vec<_> = (0..size)
            .map(|n| {
                (observation::HANN_HALF
                    - observation::HANN_HALF
                        * (std::f32::consts::TAU * n as f32 / size as f32).cos())
                .sqrt()
            })
            .collect();
        let scale = 1.0 / (size as f32 * window.iter().map(|v| v * v).sum::<f32>());
        let limit = (passband_hz.min(rate * observation::MAX_RATE_FRACTION) * size as f32 / rate)
            .floor() as usize;
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            history: vec![Complex32::default(); size],
            spectrum: vec![Complex32::default(); size],
            window,
            cursor: 0,
            limit,
            offset_band_hz: (
                observation::RF_FIRST_SIDEBAND_BIN as f32 * rate / size as f32,
                limit as f32 * rate / size as f32,
            ),
            scale,
        }
    }

    pub fn push(&mut self, sample: Complex32) -> Option<SidebandObservation> {
        self.history[self.cursor] = sample;
        self.cursor += 1;
        if self.cursor != self.history.len() {
            return None;
        }
        self.cursor = 0;
        if self.limit < observation::RF_FIRST_SIDEBAND_BIN {
            return None;
        }
        for (bin, value) in self.spectrum.iter_mut().enumerate() {
            *value = self.history[bin] * self.window[bin];
        }
        self.fft
            .process_with_scratch(&mut self.spectrum, &mut self.scratch);
        let (mut lower, mut upper, mut cross) = (0.0, 0.0, Complex32::default());
        for bin in observation::RF_FIRST_SIDEBAND_BIN..=self.limit {
            let l = self.spectrum[self.spectrum.len() - bin];
            let u = self.spectrum[bin];
            lower += l.norm_sqr();
            upper += u.norm_sqr();
            cross += l * u;
        }
        Some(SidebandObservation {
            domain: SidebandDomain::RfBaseband,
            offset_band_hz: self.offset_band_hz,
            lower_power: lower * self.scale,
            upper_power: upper * self.scale,
            coherence_power: (cross.norm_sqr() / (lower * upper).max(NORMALIZATION_FLOOR))
                .clamp(0.0, 1.0),
        })
    }
}
