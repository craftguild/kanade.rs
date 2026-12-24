use crate::{NoiseModelObservation, PilotObservation, QuadratureObservation, Stamp};

/// One-sided MPX noise PSD coefficients in amplitude squared per Hz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioNoisePrior {
    pub epoch: u64,
    pub end_sample: u64,
    pub window_samples: usize,
    pub rate: f32,
    pub slope: f32,
    pub flat: f32,
    pub anchor_shape: f32,
    /// Receiver qualification, not a calibrated probability.
    pub confidence: f32,
}

impl AudioNoisePrior {
    pub fn from_model(epoch: u64, model: NoiseModelObservation) -> Option<Self> {
        if !model.rate.is_finite() || model.rate <= 0.0 || model.fft_size < 8 {
            return None;
        }
        let scale = 4.0 / (model.rate * model.fft_size as f32);
        let bin = |hz: f32| (hz * model.fft_size as f32 / model.rate).round();
        let anchor_bin = ((bin(60_000.0) + bin(74_000.0)) * 0.5).floor();
        let anchor_shape = 4.0
            * (std::f32::consts::PI * anchor_bin / model.fft_size as f32)
                .sin()
                .powi(2);
        let (slope, flat) = (model.slope * scale, model.flat * scale);
        if !slope.is_finite() || !flat.is_finite() || slope < 0.0 || flat < 0.0 {
            return None;
        }
        (slope + flat > 0.0).then_some(Self {
            epoch,
            end_sample: model.sample,
            window_samples: model.fft_size,
            rate: model.rate,
            slope,
            flat,
            anchor_shape,
            confidence: 1.0,
        })
    }

    pub fn matches(self, source: Stamp) -> bool {
        let Some(position) = source.end_sample.checked_sub(source.delay_samples as u64) else {
            return false;
        };
        self.epoch == source.epoch
            && self.rate == source.rate
            && self.confidence > 0.0
            && self.confidence <= 1.0
            && position >= self.end_sample
            && position - self.end_sample <= self.window_samples as u64
    }
}

/// Audio and its evidence share the source clock; output counts use audio_rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioNrContext {
    pub source: Stamp,
    pub audio_sample: u64,
    pub audio_rate: f32,
    pub noise: Option<AudioNoisePrior>,
    pub pilot: Option<PilotObservation>,
    pub quadrature: Option<QuadratureObservation>,
}
