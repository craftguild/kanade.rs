//! Quadrature noise observation from US6738610B1.
//! Google Patents lists the source as Expired - Fee Related:
//! https://patents.google.com/patent/US6738610B1/en
//! Coherent mixing, matched lowpass filtering, squaring and averaging.
//! Lock and signal-leakage checks are receiver-specific integration.
#![forbid(unsafe_code)]
mod lowpass;
use lowpass::Lowpass;
use nr_core::{
    Domain, EPSILON, Frame, QuadratureObservation, QuadratureStatus, Signal, Specification, Stage,
    smoothing, stereo_carriers,
};
use std::f32::consts::TAU;

pub const PUBLICATION_ID: &str = "US6738610B1";
pub const RELATED_PUBLICATION_ID: &str = "EP1081870A1";
pub const BANDWIDTH_HZ: f32 = 5000.0;

// Digital filter and observation qualification are local receiver choices.
const AVERAGING_SECONDS: f32 = 0.060;
const WARMUP_SECONDS: f32 = 0.100;
const MAX_SIGNAL_COHERENCE: f32 = 0.2;
const LEAKAGE_LAGS_SECONDS: [f32; 3] = [0.000125, 0.00025, 0.0005];

pub struct NoiseDetector {
    rate: f32,
    in_phase: Lowpass,
    quadrature: Lowpass,
    in_power: f32,
    noise_power: f32,
    cross: f32,
    step: f32,
    stable: usize,
    noise_bandwidth: f32,
    in_history: Vec<f32>,
    history_cursor: usize,
    lags: [usize; 3],
    lag_cross: [f32; 3],
}

impl NoiseDetector {
    pub fn new(rate: f32) -> Self {
        assert!(
            rate.is_finite() && rate >= 128_000.0,
            "A WFM multiplex rate is required"
        );
        let filter = Lowpass::new(rate, BANDWIDTH_HZ);
        let resolution = rate / 8192.0;
        let noise_bandwidth = (0..4096)
            .map(|bin| filter.power_response(bin as f32 * resolution, rate))
            .sum::<f32>()
            * resolution;
        Self {
            rate,
            in_phase: filter.clone(),
            quadrature: filter,
            in_power: 0.0,
            noise_power: 0.0,
            cross: 0.0,
            step: smoothing(rate, 1, AVERAGING_SECONDS),
            stable: 0,
            noise_bandwidth,
            in_history: vec![0.0; (rate * 0.0005).ceil() as usize + 1],
            history_cursor: 0,
            lags: LEAKAGE_LAGS_SECONDS.map(|seconds| (rate * seconds).round() as usize),
            lag_cross: [0.0; 3],
        }
    }

    pub fn equivalent_noise_bandwidth_hz(&self) -> f32 {
        self.noise_bandwidth
    }
}

impl Stage for NoiseDetector {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(nr_core::Geometry::stream(self.rate))
    }
    fn specification(&self) -> Specification {
        Specification {
            id: PUBLICATION_ID,
            domain: Domain::Multiplex,
            requires: 0,
            provides: 0,
            invalidates: 0,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Multiplex(samples) = &frame.signal else {
            return;
        };
        let source = frame.observations.pilot;
        let phase = frame.observations.pilot_phase.unwrap_or(0.0);
        let valid = source.is_some_and(|p| p.locked) && frame.observations.pilot_phase.is_some();
        for (index, sample) in samples.iter().enumerate() {
            let at_sample = phase - TAU * 19_000.0 / self.rate * (samples.len() - 1 - index) as f32;
            let (in_phase, quadrature) = stereo_carriers(at_sample);
            let i = self.in_phase.push(2.0 * sample * in_phase);
            let q = self.quadrature.push(2.0 * sample * quadrature);
            self.in_power += self.step * (i * i - self.in_power);
            self.noise_power += self.step * (q * q - self.noise_power);
            self.cross += self.step * (i * q - self.cross);
            for (index, lag) in self.lags.iter().enumerate() {
                let at =
                    (self.history_cursor + self.in_history.len() - lag) % self.in_history.len();
                self.lag_cross[index] +=
                    self.step * (self.in_history[at] * q - self.lag_cross[index]);
            }
            self.in_history[self.history_cursor] = i;
            self.history_cursor = (self.history_cursor + 1) % self.in_history.len();
            self.stable = if valid {
                self.stable.saturating_add(1)
            } else {
                0
            };
        }
        // Include lagged evidence for phase-distorted wanted components whose
        // in-phase/quadrature correlation is zero at lag zero.
        let cross = self
            .lag_cross
            .iter()
            .copied()
            .fold(self.cross.abs(), |peak, value| peak.max(value.abs()));
        let coherence =
            (cross * cross / (self.in_power * self.noise_power).max(EPSILON)).clamp(0.0, 1.0);
        let status = if !valid {
            QuadratureStatus::Unsynchronized
        } else if coherence > MAX_SIGNAL_COHERENCE {
            QuadratureStatus::SignalLeakage
        } else if self.stable < (self.rate * WARMUP_SECONDS) as usize {
            QuadratureStatus::WarmingUp
        } else {
            QuadratureStatus::Usable
        };
        frame.observations.quadrature = Some(QuadratureObservation {
            status,
            noise_power: self.noise_power.max(0.0),
            in_phase_power: self.in_power.max(0.0),
            coherence_power: coherence,
            bandwidth_hz: self.noise_bandwidth,
            confidence: if status == QuadratureStatus::Usable {
                source.map_or(0.0, |p| p.confidence) * (1.0 - coherence)
            } else {
                0.0
            },
            sample: frame.stamp.end_sample,
        });
    }

    fn reset(&mut self) {
        *self = Self::new(self.rate);
    }
}
