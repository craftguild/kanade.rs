//! Cross-spectral Wiener evidence adapted to redundant FM DSB sidebands.
//! McCowan–Bourlard, IDIAP 01-40 (revised 2002), reviews the Zelinski basis:
//! https://publications.idiap.ch/downloads/reports/2001/rr01-40.pdf
//! Assumes approximately uncorrelated noise across received sidebands.
//! Coherent evidence relaxes attenuation of received content.
//! Confidence and preservation weights are receiver-specific adaptations.
#![forbid(unsafe_code)]
use nr_core::{
    Domain, EPSILON, Frame, NOISE, POWER, Signal, Specification, Stage, TARGETS, smoothing,
    stereo_carriers,
};
use num_complex::Complex32;
use std::f32::consts::TAU;

// Receiver confidence/preservation policy; correlation is not a calibrated probability.
const CROSS_SECONDS: f32 = 0.100;
const CURRENT_SECONDS: f32 = 0.010;
const OPEN_SECONDS: f32 = 0.030;
const CLOSE_SECONDS: f32 = 0.002;
const WARMUP_SECONDS: f32 = 0.100;
const MIN_AMPLITUDE_GAIN: f32 = 0.12;
const MID_SNR_START: f32 = 2.0;
const MID_SNR_RAMP: f32 = 4.0;
const MID_COHERENCE_START: f32 = 0.014;
const MID_COHERENCE_RAMP: f32 = 0.034;
const SPARSE_DISTORTION_WEIGHT: f32 = 0.2;
const DIFFUSE_RELAXATION: f32 = 0.16;

pub struct SidebandEvidence {
    geometry: nr_core::Geometry,
    carrier: usize,
    limit: usize,
    cross: Vec<Complex32>,
    mid_cross: Vec<Complex32>,
    mid_power: Vec<f32>,
    noise: Vec<f32>,
    ratios: Vec<f32>,
    alpha: f32,
    current_step: f32,
    current: f32,
    presence: f32,
    open: f32,
    close: f32,
    ready: f32,
    ready_step: f32,
}

impl SidebandEvidence {
    pub fn new(rate: f32, size: usize, hop: usize) -> Self {
        assert!(
            rate > 106_000.0,
            "FM sidebands require sufficient multiplex bandwidth"
        );
        let bin = |hz: f32| (hz * size as f32 / rate).round() as usize;
        let limit = bin(15_000.0);
        Self {
            geometry: nr_core::Geometry::spectral(rate, size, hop),
            carrier: bin(38_000.0),
            limit,
            cross: vec![Complex32::default(); limit + 1],
            mid_cross: vec![Complex32::default(); limit + 1],
            mid_power: vec![0.0; limit + 1],
            noise: vec![0.0; limit + 1],
            ratios: vec![0.0; limit + 1],
            alpha: smoothing(rate, hop, CROSS_SECONDS),
            current_step: smoothing(rate, hop, CURRENT_SECONDS),
            current: 0.0,
            presence: 0.0,
            open: smoothing(rate, hop, OPEN_SECONDS),
            close: smoothing(rate, hop, CLOSE_SECONDS),
            ready: -1.0,
            ready_step: hop as f32 / (rate * WARMUP_SECONDS),
        }
    }
}

impl Stage for SidebandEvidence {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "received-dsb-cross-spectrum",
            domain: Domain::Spectrum,
            requires: POWER | NOISE | TARGETS,
            provides: TARGETS,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        // Raw time-domain PLL phase evaluated at this analysis window's center.
        // Avoid deriving synchronization from an NR-created FFT pilot peak.
        let Some(phase) = frame.observations.pilot_phase else {
            return;
        };
        if !frame.observations.pilot.is_some_and(|p| p.locked) {
            return;
        }
        let center_phase =
            phase - TAU * 19_000.0 / frame.stamp.rate * (data.bins.len() as f32 * 0.5 - 1.0);
        let (in_phase, quadrature) = stereo_carriers(center_phase);
        let carrier = Complex32::new(in_phase, quadrature);
        let aligned = carrier
            * if self.carrier.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
        let rotation = (carrier * carrier).conj();
        let mut total = 0.0;
        let mut instant = 0.0;
        let mut signal_sum = 0.0;
        let mut signal_squared = 0.0;
        self.ready = (self.ready + self.ready_step).min(1.0);
        for bin in 1..=self.limit {
            let lower = self.carrier - bin;
            let upper = self.carrier + bin;
            let side = data.bins[upper] * aligned.conj() + data.bins[lower].conj() * aligned;
            let cross = side * data.bins[bin].conj();
            let tracked_mid = &mut self.mid_cross[bin];
            *tracked_mid += self.alpha * (cross - *tracked_mid);
            self.mid_power[bin] += self.alpha * (data.bins[bin].norm_sqr() - self.mid_power[bin]);
            let noise = data.noise[lower] + data.noise[upper];
            let coherent =
                self.mid_cross[bin].norm_sqr() / (self.mid_power[bin] * noise).max(EPSILON);
            let mid_presence = ((data.powers[bin] / data.noise[bin].max(EPSILON) - MID_SNR_START)
                / MID_SNR_RAMP)
                .clamp(0.0, 1.0);
            let presence = mid_presence
                * ((coherent - MID_COHERENCE_START) / MID_COHERENCE_RAMP).clamp(0.0, 1.0);
            let shared = data.targets[bin];
            for sideband in [lower, upper] {
                data.targets[sideband] = data.targets[sideband]
                    .max(MIN_AMPLITUDE_GAIN + presence * (shared - MIN_AMPLITUDE_GAIN));
            }
            let observed = data.bins[upper] * data.bins[lower] * rotation;
            let tracked_side = &mut self.cross[bin];
            *tracked_side += self.alpha * (observed - *tracked_side);
            let scale = (data.noise[lower] * data.noise[upper]).sqrt();
            self.noise[bin] += self.alpha * (scale - self.noise[bin]);
            self.ratios[bin] = self.cross[bin].re / self.noise[bin].max(EPSILON);
            instant += observed.re / self.noise[bin].max(EPSILON);
            total += self.ratios[bin];
            let wanted = (self.ratios[bin] - 2.0 * self.alpha.sqrt()).max(0.0);
            signal_sum += wanted;
            signal_squared += wanted * wanted;
        }
        let sigma = (1.5 * self.alpha / self.limit as f32).sqrt();
        self.current += self.current_step * (instant / self.limit as f32 - self.current);
        let mean = total / self.limit as f32;
        let present = ((self.current / mean.max(2.0 * sigma) - 0.3) / 0.4).clamp(0.0, 1.0);
        let speed = if present > self.presence {
            self.open
        } else {
            self.close
        };
        self.presence += speed * (present - self.presence);
        let broad =
            ((mean / sigma - 2.0) / 2.0).clamp(0.0, 1.0) * self.ready.max(0.0) * self.presence;
        let coverage = signal_sum * signal_sum / (self.limit as f32 * signal_squared).max(EPSILON);
        let diffuse = ((coverage - 0.2) / 0.2).clamp(0.0, 1.0);
        let distortion = SPARSE_DISTORTION_WEIGHT - DIFFUSE_RELAXATION * diffuse;
        for bin in 1..=self.limit {
            let first = bin.saturating_sub(2).max(1);
            let last = (bin + 2).min(self.limit);
            let (mut sum, mut weights, mut squared) = (0.0, 0.0, 0.0);
            for nearby in first..=last {
                let weight = (3 - nearby.abs_diff(bin)) as f32;
                sum += weight * self.ratios[nearby];
                weights += weight;
                squared += weight * weight;
            }
            let uncertainty = (1.5 * self.alpha * squared / (weights * weights)).sqrt();
            let wanted = (sum / weights - uncertainty)
                .max(0.0)
                .min((self.ratios[bin] - 2.0 * self.alpha.sqrt()).max(0.0));
            let lower = self.carrier - bin;
            let upper = self.carrier + bin;
            let balance = 2.0 * (data.noise[lower] * data.noise[upper]).sqrt()
                / (data.noise[lower] + data.noise[upper]).max(EPSILON);
            let snr = wanted * balance;
            let gain = MIN_AMPLITUDE_GAIN
                + broad * (snr / (snr + distortion) - MIN_AMPLITUDE_GAIN).max(0.0);
            for sideband in [self.carrier - bin, self.carrier + bin] {
                data.targets[sideband] = data.targets[sideband].max(gain).min(1.0);
            }
        }
    }
    fn reset(&mut self) {
        self.cross.fill(Complex32::default());
        self.mid_cross.fill(Complex32::default());
        self.mid_power.fill(0.0);
        self.noise.fill(0.0);
        self.ratios.fill(0.0);
        self.current = 0.0;
        self.presence = 0.0;
        self.ready = -1.0;
    }
}
