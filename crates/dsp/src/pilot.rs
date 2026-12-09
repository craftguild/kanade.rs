use crate::{
    PilotObservation,
    nr_parameters::{fm, pilot},
};
use std::f32::consts::TAU;

/// Pilot-tone recovery for ITU-R BS.450, section 2.2. Audio policy never gates
/// this tracker. Its loop/lock/quality constants are receiver-specific tuning.
/// https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.450-4-201910-I!!PDF-E.pdf
pub struct PilotTracker {
    phase: f32,
    correction: f32,
    detector: [f32; 2],
    rate: f32,
    stable_samples: usize,
    detector_alpha: f32,
}

impl PilotTracker {
    pub fn new(rate: f32) -> Self {
        Self {
            phase: 0.0,
            correction: 0.0,
            detector: [0.0; 2],
            rate,
            stable_samples: 0,
            detector_alpha: 1.0 - (-TAU * pilot::DETECTOR_CUTOFF_HZ / rate).exp(),
        }
    }

    /// Return the phase for this input sample, before advancing the oscillator.
    pub fn push(&mut self, mpx: f32) -> (f32, PilotObservation) {
        let phase = self.phase;
        let (sin, cos) = phase.sin_cos();
        self.detector[0] += self.detector_alpha * (mpx * cos - self.detector[0]);
        self.detector[1] += self.detector_alpha * (-mpx * sin - self.detector[1]);
        let amplitude = 2.0 * self.detector[0].hypot(self.detector[1]);
        let error = self.detector[1].atan2(self.detector[0]);
        let tracking = amplitude > pilot::TRACKING_MIN_AMPLITUDE;
        if tracking {
            self.correction = (self.correction + pilot::FREQUENCY_UPDATE_PER_SAMPLE * error).clamp(
                -pilot::MAX_FREQUENCY_CORRECTION_RADIANS,
                pilot::MAX_FREQUENCY_CORRECTION_RADIANS,
            );
        }
        self.phase = (phase
            + TAU * fm::PILOT_HZ / self.rate
            + self.correction
            + if tracking {
                pilot::PHASE_UPDATE_PER_SAMPLE * error
            } else {
                0.0
            })
        .rem_euclid(TAU);
        if amplitude > pilot::LOCK_MIN_AMPLITUDE
            && error.abs() < pilot::LOCK_MAX_PHASE_ERROR_RADIANS
        {
            self.stable_samples += 1;
        } else {
            self.stable_samples = 0;
        }
        let strength = ((amplitude - pilot::LOCK_MIN_AMPLITUDE)
            / (pilot::AUTO_FULL_AMPLITUDE - pilot::LOCK_MIN_AMPLITUDE))
            .clamp(0.0, 1.0);
        let phase_quality =
            (1.0 - (error / pilot::LOCK_MAX_PHASE_ERROR_RADIANS).powi(2)).clamp(0.0, 1.0);
        (
            phase,
            PilotObservation {
                amplitude,
                phase_error: error,
                confidence: strength * phase_quality,
                locked: self.stable_samples > (self.rate * pilot::LOCK_STABLE_SECONDS) as usize,
            },
        )
    }
}
