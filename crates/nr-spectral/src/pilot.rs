use nr_core::{Domain, Frame, PilotObservation, Signal, Specification, Stage};
use std::f32::consts::TAU;

/// Simplified digital PLL for the ITU-R BS.450 pilot. Loop gains and quality
/// thresholds are local receiver choices, not calibrated probabilities.
pub struct PilotTracker {
    phase: f32,
    correction: f32,
    detector: [f32; 2],
    rate: f32,
    stable: usize,
    step: f32,
}

impl PilotTracker {
    pub fn new(rate: f32) -> Self {
        Self {
            phase: 0.0,
            correction: 0.0,
            detector: [0.0; 2],
            rate,
            stable: 0,
            step: 1.0 - (-TAU * 150.0 / rate).exp(),
        }
    }

    pub fn push(&mut self, sample: f32) -> (f32, PilotObservation) {
        let phase = self.phase;
        let (sin, cos) = phase.sin_cos();
        self.detector[0] += self.step * (sample * cos - self.detector[0]);
        self.detector[1] += self.step * (-sample * sin - self.detector[1]);
        let amplitude = 2.0 * self.detector[0].hypot(self.detector[1]);
        let error = self.detector[1].atan2(self.detector[0]);
        let tracking = amplitude > 0.015;
        if tracking {
            self.correction = (self.correction + 0.000_000_5 * error).clamp(-0.003, 0.003);
        }
        self.phase = (phase
            + TAU * 19_000.0 / self.rate
            + self.correction
            + if tracking { 0.0005 * error } else { 0.0 })
        .rem_euclid(TAU);
        self.stable = if amplitude > 0.02 && error.abs() < 0.5 {
            self.stable.saturating_add(1)
        } else {
            0
        };
        let strength = ((amplitude - 0.02) / (0.06 - 0.02)).clamp(0.0, 1.0);
        let phase_quality = (1.0 - (error / 0.5).powi(2)).clamp(0.0, 1.0);
        (
            phase,
            PilotObservation {
                amplitude,
                phase_error: error,
                confidence: strength * phase_quality,
                locked: self.stable > (self.rate * 0.060) as usize,
            },
        )
    }
}

pub struct PilotStage {
    tracker: PilotTracker,
}

impl PilotStage {
    pub fn new(rate: f32) -> Self {
        Self {
            tracker: PilotTracker::new(rate),
        }
    }
}

impl Stage for PilotStage {
    fn geometry(&self) -> Option<nr_core::Geometry> {
        Some(nr_core::Geometry::stream(self.tracker.rate))
    }
    fn specification(&self) -> Specification {
        Specification {
            id: "raw-fm-pilot",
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
        for sample in samples.iter() {
            let (phase, pilot) = self.tracker.push(*sample);
            frame.observations.pilot = Some(pilot);
            frame.observations.pilot_phase = Some(phase);
            frame.observations.delayed_pilot = Some(pilot);
        }
    }
    fn reset(&mut self) {
        self.tracker = PilotTracker::new(self.tracker.rate);
    }
}
