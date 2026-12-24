//! Bounded power-threshold impulse substitution for complex input.
//! Detected impulses are replaced with the previous accepted sample.
#![forbid(unsafe_code)]
use nr_core::{Domain, Frame, Signal, Specification, Stage};
use num_complex::Complex32;

// Per-complex-sample tracking and substitution policy, not a paper constant.
const INITIAL_POWER: f32 = 0.1;
const MIN_TRACKED_POWER: f32 = 1e-6;
const IMPULSE_POWER_RATIO: f32 = 16.0;
const POWER_UPDATE: f32 = 0.002;
const MAX_SUBSTITUTED_SAMPLES: usize = 8;

pub struct ImpulseBlanker {
    tracked_power: f32,
    accepted: Complex32,
    consecutive: usize,
}

impl Default for ImpulseBlanker {
    fn default() -> Self {
        Self {
            tracked_power: INITIAL_POWER,
            accepted: Complex32::default(),
            consecutive: 0,
        }
    }
}

impl Stage for ImpulseBlanker {
    fn specification(&self) -> Specification {
        Specification {
            id: "complex-impulse-substitution",
            domain: Domain::Complex,
            requires: 0,
            provides: 0,
            invalidates: u8::MAX,
        }
    }

    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Complex(samples) = &mut frame.signal else {
            return;
        };
        for sample in samples.iter_mut() {
            let power = sample.norm_sqr();
            frame.observations.input_power = power;
            if power > IMPULSE_POWER_RATIO * self.tracked_power.max(MIN_TRACKED_POWER) {
                self.consecutive += 1;
                if self.consecutive <= MAX_SUBSTITUTED_SAMPLES {
                    *sample = self.accepted;
                    continue;
                }
                // A sustained rise is a new level, not an indefinitely blanked impulse.
                self.tracked_power = power;
            } else {
                self.consecutive = 0;
            }
            self.tracked_power += POWER_UPDATE * (power - self.tracked_power);
            self.accepted = *sample;
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}
