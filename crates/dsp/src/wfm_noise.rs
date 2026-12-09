use crate::nr_parameters::fm;
use crate::{
    PilotObservation, SignalObservations, fm_noise::FmNoiseReduction, pilot::PilotTracker,
};

/// Keep the established stereo estimator when the raw pilot is reliable, and
/// resolve mono-program harmonics with a longer window otherwise. Both streams
/// share the longer delay so a pilot change does not splice different instants.
pub struct WfmNoiseReduction {
    filters: Option<Filters>,
    pilot: PilotTracker,
    delayed: PilotObservation,
}

struct Filters {
    mono: FmNoiseReduction,
    stereo: FmNoiseReduction,
    alignment: Vec<f32>,
    validity: Vec<PilotObservation>,
    validity_cursor: usize,
    cursor: usize,
    blend: f32,
    alpha: f32,
}

impl WfmNoiseReduction {
    pub fn new(rate: f32, enabled: bool) -> Self {
        Self {
            filters: enabled.then(|| Filters::new(rate)),
            pilot: PilotTracker::new(rate),
            delayed: PilotObservation::default(),
        }
    }

    pub fn push(&mut self, sample: f32, observations: &mut SignalObservations) -> f32 {
        let (_, pilot) = self.pilot.push(sample);
        observations.pilot = Some(pilot);
        match &mut self.filters {
            Some(filters) => {
                let (output, delayed) = filters.push(sample, observations);
                self.delayed = delayed;
                output
            }
            None => {
                self.delayed = pilot;
                sample
            }
        }
    }

    pub fn delayed_pilot(&self) -> PilotObservation {
        self.delayed
    }
}

impl Filters {
    fn new(rate: f32) -> Self {
        let mono = FmNoiseReduction::new(rate, true, false);
        let stereo = FmNoiseReduction::new(rate, true, true);
        let alignment = vec![0.0; mono.delay_samples() - stereo.delay_samples()];
        let validity = vec![PilotObservation::default(); mono.delay_samples()];
        Self {
            mono,
            stereo,
            alignment,
            validity,
            validity_cursor: 0,
            cursor: 0,
            blend: 0.0,
            alpha: -(-1.0 / (rate * fm::PILOT_BLEND_SECONDS)).exp_m1(),
        }
    }

    fn push(
        &mut self,
        sample: f32,
        observations: &mut SignalObservations,
    ) -> (f32, PilotObservation) {
        // A denoiser must not create pilot validity from a noise peak. Align
        // source confidence to the same delayed sample delivered to the decoder.
        let delayed = self.validity[self.validity_cursor];
        let pilot = observations.pilot.unwrap_or_default();
        self.validity[self.validity_cursor] = pilot;
        self.validity_cursor = (self.validity_cursor + 1) % self.validity.len();
        let mono = self.mono.push(sample, observations);
        let stereo = self.stereo.push(sample, observations);
        let aligned = self.alignment[self.cursor];
        self.alignment[self.cursor] = stereo;
        self.cursor = (self.cursor + 1) % self.alignment.len();
        let target = if pilot.locked { 1.0 } else { 0.0 };
        self.blend += self.alpha * (target - self.blend);
        (mono + self.blend * (aligned - mono), delayed)
    }
}
