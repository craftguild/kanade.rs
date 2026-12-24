//! Gerkmann–Hendriks (2012), doi:10.1109/TASL.2011.2180896, eq. 18, 22–24.
//! Linear-power, independent-bin SPP/MMSE tracking. FM priors and learning
//! bounds are receiver-specific integration parameters.
#![forbid(unsafe_code)]
mod minimum;
pub use minimum::MinimumStatistics;
use nr_core::{Domain, EPSILON, Frame, NOISE, POWER, Signal, Specification, Stage, smoothing};

// Paper settings at its reference hop; prior bounds are receiver choices.
const PAPER_HOP_SECONDS: f32 = 0.016;
const PAPER_NOISE_MEMORY: f32 = 0.8;
const PAPER_PRESENCE_MEMORY: f32 = 0.9;
const PRESENT_SNR: f32 = 31.622_776;
const STAGNATION_PRESENCE: f32 = 0.99;
const MIN_PRIOR_RATIO: f32 = 0.1;
const MAX_PRIOR_RATIO: f32 = 1.25;

pub struct NoiseTracker {
    geometry: nr_core::Geometry,
    noise: Vec<f32>,
    reference: Vec<f32>,
    presence: Vec<f32>,
    noise_step: f32,
    presence_step: f32,
}

impl NoiseTracker {
    pub fn new(rate: f32, size: usize, hop: usize, limit_hz: f32) -> Self {
        let bins = (limit_hz * size as f32 / rate).round() as usize + 1;
        Self {
            geometry: nr_core::Geometry::spectral(rate, size, hop),
            noise: vec![0.0; bins],
            reference: vec![0.0; bins],
            presence: vec![0.0; bins],
            noise_step: smoothing(rate, hop, -PAPER_HOP_SECONDS / PAPER_NOISE_MEMORY.ln()),
            presence_step: smoothing(rate, hop, -PAPER_HOP_SECONDS / PAPER_PRESENCE_MEMORY.ln()),
        }
    }
}

impl Stage for NoiseTracker {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(self.geometry)
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "spp-mmse-2012",
            domain: Domain::Spectrum,
            requires: POWER | NOISE,
            provides: NOISE | nr_core::PRESENCE,
            invalidates: 0,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(spectrum) = &mut frame.signal else {
            return;
        };
        for bin in 0..self.noise.len() {
            let reference = spectrum.reference[bin].max(EPSILON);
            let previous = self.noise[bin];
            let mut noise = if previous == 0.0 {
                reference
            } else {
                // Rebase to the independently measured reference, including
                // startup. Clipping this ratio can leave a newly available
                // noise observation permanently below its own power scale.
                previous * (reference / self.reference[bin].max(EPSILON))
            };
            self.reference[bin] = reference;
            let power = spectrum.bins[bin].norm_sqr().max(EPSILON);
            let gamma = power / noise.max(EPSILON);
            let mut probability = 1.0
                / (1.0 + (1.0 + PRESENT_SNR) * (-gamma * PRESENT_SNR / (1.0 + PRESENT_SNR)).exp());
            self.presence[bin] += self.presence_step * (probability - self.presence[bin]);
            if self.presence[bin] > STAGNATION_PRESENCE {
                probability = probability.min(STAGNATION_PRESENCE);
            }
            noise += self.noise_step * (1.0 - probability) * (power - noise);
            // Explicit receiver prior bound protects persistent quiet programs.
            noise = noise.clamp(reference * MIN_PRIOR_RATIO, reference * MAX_PRIOR_RATIO);
            self.noise[bin] = noise;
            spectrum.noise[bin] = noise;
            spectrum.presence[bin] = self.presence[bin];
        }
    }

    fn reset(&mut self) {
        self.noise.fill(0.0);
        self.reference.fill(0.0);
        self.presence.fill(0.0);
    }
}
