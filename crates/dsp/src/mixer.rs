use num_complex::{Complex32, Complex64};
use std::f64::consts::TAU;

const NORMALIZATION_INTERVAL: usize = 4096;

/// Continuous frequency translation without trigonometry at the RF sample rate.
pub(crate) struct Mixer {
    carrier: Complex64,
    rotation: Complex64,
    remaining: usize,
}

impl Mixer {
    pub fn new(offset_hz: f32, sample_rate: f32) -> Self {
        Self {
            carrier: Complex64::new(1.0, 0.0),
            rotation: Complex64::from_polar(1.0, -TAU * offset_hz as f64 / sample_rate as f64),
            remaining: NORMALIZATION_INTERVAL,
        }
    }

    pub fn push(&mut self, sample: Complex32) -> Complex32 {
        let output = sample * Complex32::new(self.carrier.re as f32, self.carrier.im as f32);
        self.carrier *= self.rotation;
        self.remaining -= 1;
        if self.remaining == 0 {
            self.carrier /= self.carrier.norm();
            self.remaining = NORMALIZATION_INTERVAL;
        }
        output
    }
}
