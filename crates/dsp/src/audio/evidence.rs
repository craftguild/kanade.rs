use nr_core::{AudioNoisePrior, AudioNrContext, PilotObservation, SignalObservations, Stamp};
use std::collections::VecDeque;

pub(super) struct Evidence {
    priors: VecDeque<(AudioNoisePrior, Option<nr_core::QuadratureObservation>)>,
    pilots: Vec<Option<PilotObservation>>,
    mute: Vec<bool>,
    pilot_cursor: usize,
    mute_cursor: usize,
    epoch: u64,
}

#[cfg(test)]
mod tests;

impl Evidence {
    pub fn new(upstream_delay: usize) -> Self {
        Self {
            priors: VecDeque::with_capacity(32),
            pilots: vec![None; 63],
            mute: vec![true; upstream_delay + 63],
            pilot_cursor: 0,
            mute_cursor: 0,
            epoch: 0,
        }
    }
    pub fn push(
        &mut self,
        source: Stamp,
        observations: SignalObservations,
        muted: bool,
    ) -> (AudioNrContext, bool) {
        if source.epoch != self.epoch {
            self.priors.clear();
            self.pilots.fill(None);
            self.mute.fill(true);
            self.epoch = source.epoch;
        }
        if let Some(model) = observations.noise_model
            && self
                .priors
                .back()
                .is_none_or(|p| p.0.end_sample != model.sample)
            && let Some(prior) = AudioNoisePrior::from_model(source.epoch, model)
        {
            if self.priors.len() == 32 {
                self.priors.pop_front();
            }
            self.priors.push_back((prior, observations.quadrature));
        }
        let prior = self
            .priors
            .iter()
            .rev()
            .find(|p| p.0.matches(source))
            .copied();
        let pilot = self.pilots[self.pilot_cursor];
        self.pilots[self.pilot_cursor] = observations.delayed_pilot;
        self.pilot_cursor = (self.pilot_cursor + 1) % self.pilots.len();
        let delayed_mute = self.mute[self.mute_cursor];
        self.mute[self.mute_cursor] = muted;
        self.mute_cursor = (self.mute_cursor + 1) % self.mute.len();
        (
            AudioNrContext {
                source,
                noise: prior.map(|p| p.0),
                quadrature: prior.and_then(|p| p.1),
                pilot,
                ..Default::default()
            },
            delayed_mute,
        )
    }
}
