//! Ephraim–Malah LSA (1985), doi:10.1109/TASSP.1985.1164550, eq. 20–22.
//! The floor, signal-preservation weight and upper-envelope regularization
//! are explicit receiver adaptations, not a reproduction of a speech system.
#![forbid(unsafe_code)]
mod integral;
use nr_core::{
    Domain, EPSILON, Frame, NOISE, POWER, Signal, Specification, Stage, TARGETS, smoothing,
};

// Receiver tuning; the analytic 1/2 factor in the LSA equation is mathematical.
const PRIOR_MEMORY_SECONDS: f32 = 0.100;
const MIN_PRIOR_SNR: f32 = 1e-6;
const MIN_AMPLITUDE_GAIN: f32 = 0.2;
const DISTORTION_WEIGHT: f32 = 0.15;
const PRESENCE_START: f32 = 0.2;
const PRESENCE_RAMP: f32 = 0.2;
const ENVELOPE_RADIUS_HZ: f32 = 150.0;
const ENVELOPE_BLEND: f32 = 0.5;

pub struct LogMmse {
    geometry: nr_core::Geometry,
    posterior: Vec<f32>,
    envelope: Vec<f32>,
    prior_memory: f32,
    radius: usize,
}

impl LogMmse {
    pub fn new(rate: f32, size: usize, hop: usize, limit_hz: f32) -> Self {
        let bins = (limit_hz * size as f32 / rate).round() as usize + 1;
        Self {
            geometry: nr_core::Geometry::spectral(rate, size, hop),
            posterior: vec![0.0; bins],
            envelope: vec![0.0; bins],
            prior_memory: 1.0 - smoothing(rate, hop, PRIOR_MEMORY_SECONDS),
            radius: (ENVELOPE_RADIUS_HZ * size as f32 / rate).round().max(1.0) as usize,
        }
    }
}

impl Stage for LogMmse {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "log-mmse-1985",
            domain: Domain::Spectrum,
            requires: POWER | NOISE | nr_core::PRESENCE,
            provides: TARGETS,
            invalidates: 0,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(spectrum) = &mut frame.signal else {
            return;
        };
        for bin in 0..self.posterior.len() {
            let power = spectrum.bins[bin].norm_sqr().max(EPSILON);
            let noise = spectrum.noise[bin].max(EPSILON);
            let gamma = power / noise;
            let xi = (self.prior_memory * self.posterior[bin] / noise
                + (1.0 - self.prior_memory) * (gamma - 1.0).max(0.0))
            .max(MIN_PRIOR_SNR);
            let wiener = xi / (1.0 + xi);
            let v = (gamma * wiener).max(EPSILON);
            let analytic = (wiener * (0.5 * integral::e1(v)).exp()).clamp(MIN_AMPLITUDE_GAIN, 1.0);
            let wanted = (spectrum.powers[bin] - noise).max(0.0);
            let preserved = (wanted / (wanted + DISTORTION_WEIGHT * noise).max(EPSILON)).sqrt();
            let confidence =
                ((spectrum.presence[bin] - PRESENCE_START) / PRESENCE_RAMP).clamp(0.0, 1.0);
            let gain = analytic + confidence * (preserved - analytic).max(0.0);
            self.posterior[bin] = gain * gain * power;
            spectrum.targets[bin] = gain;
        }
        // Do not feed neighboring gain protection into decision-directed history.
        let last = self.envelope.len() - 1;
        for (bin, peak) in self.envelope.iter_mut().enumerate() {
            *peak = spectrum.targets
                [bin.saturating_sub(self.radius)..=(bin + self.radius).min(last)]
                .iter()
                .copied()
                .fold(0.0, f32::max);
        }
        for (bin, gain) in spectrum.targets.iter_mut().take(last + 1).enumerate() {
            let (mut value, mut weight) = (0.0, 0.0);
            for other in bin.saturating_sub(self.radius)..=(bin + self.radius).min(last) {
                let w = (self.radius + 1 - bin.abs_diff(other)) as f32;
                value += w * self.envelope[other];
                weight += w;
            }
            *gain += ENVELOPE_BLEND * (value / weight - *gain).max(0.0);
        }
    }

    fn reset(&mut self) {
        self.posterior.fill(0.0);
        self.envelope.fill(0.0);
    }
}
