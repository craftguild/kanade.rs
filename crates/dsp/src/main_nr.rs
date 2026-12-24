mod prior;
use nr_core::{
    AudioNrContext, Domain, Frame, OriginalIq, Pipeline, Signal, SignalObservations, Specification,
    SpectralMode, Stage, Stamp,
};
use nr_log_mmse::LogMmse;
use nr_spectral::{Band, GainApplication, Stft};
use nr_spp::{MinimumStatistics, NoiseTracker};
use prior::AudioPrior;

pub(crate) struct MainNr {
    filter: Stft,
    delayed: Vec<(f32, bool, AudioNrContext)>,
    cursor: usize,
    samples: u64,
    rate: f32,
    pub context: Option<AudioNrContext>,
}

impl MainNr {
    pub fn new(
        source: f32,
        rate: f32,
        limit: f32,
        taps: &[f32],
        emphasis: f32,
        post: [f32; 2],
        restore_wfm_treble: bool,
    ) -> Self {
        let size = ((rate * 0.016).ceil() as usize).next_power_of_two().max(8);
        let hop = size / 4;
        let mut stages: Vec<Box<dyn Stage>> = vec![
            Box::new(MinimumStatistics::new(rate, size, hop, limit)),
            Box::new(AudioPrior::new(source, rate, size, taps, emphasis, post)),
            Box::new(NoiseTracker::new(rate, size, hop, limit)),
            Box::new(LogMmse::new(rate, size, hop, limit)),
            Box::new(Warmup {
                samples: 0,
                required: (rate * 0.1).ceil() as usize,
            }),
        ];
        if restore_wfm_treble {
            stages.push(Box::new(crate::wfm_nr::MainTreble::new(rate, size, limit)));
        }
        stages.push(Box::new(GainApplication::new(rate, size, hop)));
        let pipeline = Pipeline::new(Domain::Spectrum, 0, stages).expect("Audio NR composition");
        Self {
            filter: Stft::new(rate, size, SpectralMode::Narrow, Band::All, pipeline),
            delayed: vec![(0.0, true, AudioNrContext::default()); size],
            cursor: 0,
            samples: 0,
            rate,
            context: None,
        }
    }
    pub fn delay_seconds(&self) -> f64 {
        self.delayed.len() as f64 / f64::from(self.rate)
    }
    pub fn ready(&self) -> bool {
        self.samples >= self.delayed.len() as u64 && self.samples as f32 >= self.rate * 0.1
    }
    pub fn push(
        &mut self,
        audio: [f32; 2],
        muted: bool,
        mut context: AudioNrContext,
        original: OriginalIq<'_>,
    ) -> ([f32; 2], bool) {
        self.samples += 1;
        context.audio_sample = self.samples;
        context.audio_rate = self.rate;
        let (side, muted_output, delayed_context) = self.delayed[self.cursor];
        self.delayed[self.cursor] = ((audio[0] - audio[1]) * 0.5, muted, context);
        self.cursor = (self.cursor + 1) % self.delayed.len();
        let mut observations = SignalObservations {
            audio: Some(context),
            ..Default::default()
        };
        let mid = self.filter.push(
            (audio[0] + audio[1]) * 0.5,
            original,
            Stamp {
                epoch: context.source.epoch,
                end_sample: self.samples,
                rate: self.rate,
                delay_samples: 0,
            },
            &mut observations,
        );
        self.context = (self.samples > self.delayed.len() as u64).then_some(delayed_context);
        ([mid + side, mid - side], muted_output)
    }
}

struct Warmup {
    samples: usize,
    required: usize,
}
impl Stage for Warmup {
    fn specification(&self) -> Specification {
        Specification {
            id: "audio-nr-warmup",
            domain: Domain::Spectrum,
            requires: nr_core::TARGETS,
            provides: nr_core::TARGETS,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        if let Signal::Spectrum(data) = &mut frame.signal {
            self.samples += data.hop;
            if self.samples < self.required {
                data.targets.fill(1.0);
            }
        }
    }
    fn reset(&mut self) {
        self.samples = 0;
    }
}

#[cfg(test)]
mod tests;
