use crate::SignalObservations;
use crate::fm_mono_noise::{MonoNoise, MonoSpectrum};
use crate::nr_parameters::{MIN_AMPLITUDE_GAIN, NORMALIZATION_FLOOR, fm};
use crate::stereo_sidebands::SidebandProtection;
use num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::{f32::consts::TAU, sync::Arc};

/// Suppress FM multiplex noise before stereo decoding, preserving pilot and sidebands.
pub struct FmNoiseReduction {
    size: usize,
    hop: usize,
    history: Vec<f32>,
    overlap: Vec<f32>,
    window: Vec<f32>,
    spectrum: Vec<Complex32>,
    scratch: Vec<Complex32>,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    noise_band: std::ops::RangeInclusive<usize>,
    noise_power: f32,
    noise_shape: Vec<f32>,
    effective_shape: Vec<f32>,
    work_powers: Vec<f32>,
    targets: Vec<f32>,
    floor_band: Option<std::ops::RangeInclusive<usize>>,
    floor_power: f32,
    powers: Vec<f32>,
    current_powers: Vec<f32>,
    gains: Vec<f32>,
    noise_alpha: f32,
    power_alpha: f32,
    current_power_alpha: f32,
    attack_alpha: f32,
    release_alpha: f32,
    sideband_protection: Option<SidebandProtection>,
    mono: Option<MonoNoise>,
    stereo_bins: Option<(usize, usize, usize)>,
    stereo_cross: Vec<Complex32>,
    coherence_alpha: f32,
    coherent_power: Vec<f32>,
    cursor: usize,
    pending: usize,
}

impl FmNoiseReduction {
    pub fn new(rate: f32, wide: bool, stereo: bool) -> Self {
        let long_mono = wide && !stereo;
        let size = if long_mono {
            fm::MONO_FFT_SAMPLES
        } else {
            fm::SHORT_FFT_SAMPLES
        };
        let hop = size / fm::HOPS_PER_WINDOW;
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let (low, high): (f32, f32) = if wide {
            fm::WFM_NOISE_BAND_HZ
        } else {
            fm::NFM_NOISE_BAND_HZ
        };
        let bin = |frequency: f32| (frequency / rate * size as f32).round() as usize;
        let smoothing = |seconds: f32| -(-(hop as f32) / (rate * seconds)).exp_m1();
        Self {
            size,
            hop,
            history: vec![0.0; size],
            overlap: vec![0.0; size],
            window: (0..size)
                .map(|n| {
                    (fm::HANN_HALF - fm::HANN_HALF * (TAU * n as f32 / size as f32).cos()).sqrt()
                })
                .collect(),
            spectrum: vec![Complex32::default(); size],
            scratch: vec![
                Complex32::default();
                forward
                    .get_inplace_scratch_len()
                    .max(inverse.get_inplace_scratch_len())
            ],
            forward,
            inverse,
            noise_band: bin(low)..=bin(high.min(rate * fm::MAX_REFERENCE_RATE_FRACTION)),
            noise_power: 0.0,
            noise_shape: (0..=size / 2)
                .map(|bin| {
                    fm::DIFFERENCE_RESPONSE_POWER_SCALE
                        * (std::f32::consts::PI * bin as f32 / size as f32)
                            .sin()
                            .powi(2)
                })
                .collect(),
            effective_shape: vec![0.0; size / 2 + 1],
            work_powers: vec![0.0; size / 2],
            targets: vec![0.0; size / 2 + 1],
            floor_band: wide.then(|| bin(fm::WFM_GUARD_BAND_HZ.0)..=bin(fm::WFM_GUARD_BAND_HZ.1)),
            floor_power: 0.0,
            powers: vec![0.0; size / 2 + 1],
            current_powers: vec![0.0; size / 2 + 1],
            gains: vec![1.0; size / 2 + 1],
            noise_alpha: smoothing(fm::NOISE_TRACKING_SECONDS),
            power_alpha: smoothing(if long_mono {
                fm::MONO_POWER_SECONDS
            } else {
                fm::SHORT_POWER_SECONDS
            }),
            current_power_alpha: smoothing(fm::CURRENT_POWER_SECONDS),
            attack_alpha: smoothing(fm::GAIN_OPEN_SECONDS),
            release_alpha: smoothing(fm::GAIN_CLOSE_SECONDS),
            sideband_protection: stereo.then(|| SidebandProtection::new(rate, size, hop)),
            mono: long_mono.then(|| MonoNoise::new(rate, size, hop)),
            stereo_bins: stereo.then(|| {
                (
                    bin(fm::PILOT_HZ),
                    bin(fm::DIFFERENCE_CARRIER_HZ),
                    bin(fm::AUDIO_LIMIT_HZ),
                )
            }),
            stereo_cross: vec![Complex32::default(); size / 2 + 1],
            coherence_alpha: smoothing(fm::COHERENCE_SECONDS),
            coherent_power: vec![0.0; size / 2 + 1],
            cursor: 0,
            pending: 0,
        }
    }

    pub fn push(&mut self, mpx: f32, observations: &mut SignalObservations) -> f32 {
        let output = self.overlap[self.cursor];
        self.overlap[self.cursor] = 0.0;
        self.history[self.cursor] = mpx;
        self.cursor = (self.cursor + 1) % self.size;
        self.pending += 1;
        if self.pending == self.hop {
            self.pending = 0;
            self.filter(observations);
        }
        output
    }

    pub fn delay_samples(&self) -> usize {
        self.size
    }

    fn filter(&mut self, observations: &mut SignalObservations) {
        for (n, value) in self.spectrum.iter_mut().enumerate() {
            *value = Complex32::new(
                self.history[(self.cursor + n) % self.size] * self.window[n],
                0.0,
            );
        }
        self.forward
            .process_with_scratch(&mut self.spectrum, &mut self.scratch);
        // Phase-discriminator noise follows the squared finite-difference response.
        let mut count = 0;
        for bin in self.noise_band.clone() {
            self.work_powers[count] = self.spectrum[bin].norm_sqr() / self.noise_shape[bin];
            count += 1;
        }
        self.work_powers[..count].sort_unstable_by(f32::total_cmp);
        let estimate = self.work_powers[count / 2] / std::f32::consts::LN_2;
        self.noise_power += self.noise_alpha * (estimate - self.noise_power);
        self.estimate_shape();
        for (bin, target) in self.targets.iter_mut().enumerate() {
            let power = self.spectrum[bin].norm_sqr().max(NORMALIZATION_FLOOR);
            self.powers[bin] += self.power_alpha * (power - self.powers[bin]);
            self.current_powers[bin] +=
                self.current_power_alpha * (power - self.current_powers[bin]);
            // A strong program's stale energy must not keep noise open after
            // it stops. The fast envelope only lowers the long estimate.
            self.powers[bin] =
                self.powers[bin].min(fm::CURRENT_POWER_CAP_RATIO * self.current_powers[bin]);
            let observed = self.powers[bin].max(NORMALIZATION_FLOOR);
            let baseline = (1.0
                - fm::SLOPE_OVERSUBTRACTION * self.noise_power * self.noise_shape[bin] / observed)
                .clamp(MIN_AMPLITUDE_GAIN, 1.0);
            // The flat component overlaps quiet wanted audio. Use bounded power
            // shrinkage for this addition with a bounded amplitude floor,
            // rather than erasing low-SNR harmonics with hard subtraction.
            let extra =
                self.noise_power * (self.effective_shape[bin] - self.noise_shape[bin]).max(0.0);
            let soft = (1.0 - fm::FLAT_OVERSUBTRACTION * extra / observed)
                .clamp(fm::FLAT_MIN_POWER_GAIN, 1.0)
                .sqrt();
            *target = (baseline * soft).max(MIN_AMPLITUDE_GAIN);
        }
        if let Some((pilot, carrier, limit)) = self.stereo_bins {
            let phase = self.spectrum[pilot] / self.spectrum[pilot].norm().max(NORMALIZATION_FLOOR);
            // Centered FFT windows add this parity sign when doubling the pilot.
            let carrier_phase = phase * phase * if carrier % 2 == 0 { 1.0 } else { -1.0 };
            for bin in 1..=limit {
                let lower = carrier - bin;
                let upper = carrier + bin;
                let side = self.spectrum[upper] * carrier_phase.conj()
                    + self.spectrum[lower].conj() * carrier_phase;
                let cross = side * self.spectrum[bin].conj();
                // Covariance and its power normalization must decay together.
                let tracked = &mut self.stereo_cross[bin];
                *tracked += self.coherence_alpha * (cross - *tracked);
                self.coherent_power[bin] += self.coherence_alpha
                    * (self.spectrum[bin].norm_sqr() - self.coherent_power[bin]);
                let side_noise =
                    self.noise_power * (self.effective_shape[lower] + self.effective_shape[upper]);
                let coherent_ratio = self.stereo_cross[bin].norm_sqr()
                    / (self.coherent_power[bin] * side_noise).max(NORMALIZATION_FLOOR);
                let mid_noise = self.noise_power * self.effective_shape[bin];
                let mid_presence = ((self.powers[bin] / mid_noise.max(NORMALIZATION_FLOOR)
                    - fm::MID_SIGNAL_SNR_START)
                    / fm::MID_SIGNAL_SNR_RAMP)
                    .clamp(0.0, 1.0);
                let presence = mid_presence
                    * ((coherent_ratio - fm::MID_SIDE_COHERENCE_START)
                        / fm::MID_SIDE_COHERENCE_RAMP)
                        .clamp(0.0, 1.0);
                let shared = self.targets[bin];
                // Preserve correlated stereo cues, never a common-program-shaped
                // noise field in an otherwise silent difference channel.
                for sideband in [lower, upper] {
                    self.targets[sideband] = self.targets[sideband]
                        .max(MIN_AMPLITUDE_GAIN + presence * (shared - MIN_AMPLITUDE_GAIN));
                }
            }
        }
        if let Some(mono) = &mut self.mono {
            mono.targets(
                MonoSpectrum {
                    spectrum: &self.spectrum,
                    powers: &self.powers,
                    shape: &self.noise_shape,
                    effective_shape: &self.effective_shape,
                    slope: self.noise_power,
                },
                observations,
                &mut self.targets,
            );
        }
        if let Some(protection) = &mut self.sideband_protection {
            protection.protect(
                &self.spectrum,
                &self.effective_shape,
                self.noise_power,
                &mut self.targets,
            );
        }
        for (bin, target) in self.targets.iter().copied().enumerate() {
            // Millisecond-scale power fluctuations must not become audible tones.
            let speed = if target > self.gains[bin] {
                self.attack_alpha
            } else {
                self.release_alpha
            };
            self.gains[bin] += speed * (target - self.gains[bin]);
            self.spectrum[bin] *= self.gains[bin];
            if bin > 0 && bin < self.size / 2 {
                self.spectrum[self.size - bin] *= self.gains[bin];
            }
        }
        self.inverse
            .process_with_scratch(&mut self.spectrum, &mut self.scratch);
        for (n, value) in self.spectrum.iter().enumerate() {
            self.overlap[(self.cursor + n) % self.size] +=
                value.re * self.window[n] / (fm::OVERLAP_ADD_WINDOW_SUM * self.size) as f32;
        }
    }

    fn estimate_shape(&mut self) {
        self.effective_shape.copy_from_slice(&self.noise_shape);
        let Some(band) = &self.floor_band else {
            return;
        };
        let count = band.clone().count();
        for (slot, bin) in band.clone().enumerate() {
            self.work_powers[slot] = self.spectrum[bin].norm_sqr();
        }
        self.work_powers[..count].sort_unstable_by(f32::total_cmp);
        // Correct the small-band exponential median bias; ln(2) assumes many bins.
        let median_scale: f32 = ((count - count / 2)..=count)
            .map(|rank| 1.0 / rank as f32)
            .sum();
        let observed = self.work_powers[count / 2] / median_scale;
        self.floor_power += self.noise_alpha * (observed - self.floor_power);
        let low = self.noise_shape[(*band.start() + *band.end()) / 2];
        let high = self.noise_shape[(*self.noise_band.start() + *self.noise_band.end()) / 2];
        let predicted = self.noise_power * low;
        // Threshold noise can add a flat component to discriminator noise:
        // ITU Handbook on Satellite Communications, 3rd ed., section 4.1.3.
        // https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-42-2002-PDF-E.pdf
        // This conservative FM adaptation uses 20.5–22 kHz guard-band evidence,
        // requires excess above the derivative model and keeps its high-band anchor.
        // Supplemental carriers or pilot leakage are not proof of broadband noise.
        let confidence = (self.floor_power / predicted.max(NORMALIZATION_FLOOR)
            - fm::GUARD_EXCESS_RATIO)
            .clamp(0.0, 1.0);
        let flat = (confidence * (self.floor_power - predicted).max(0.0) / (1.0 - low / high))
            .min(self.noise_power * high);
        for (bin, value) in self.effective_shape.iter_mut().enumerate() {
            *value += flat / self.noise_power.max(NORMALIZATION_FLOOR)
                * (1.0 - self.noise_shape[bin] / high).max(0.0);
        }
    }
}
