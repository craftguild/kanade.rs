use nr_core::{
    Domain, Frame, OriginalIq, Pipeline, Signal, SignalObservations, SpectralFrame, SpectralMode,
    Stage, Stamp,
};
use nr_log_mmse::LogMmse;
use nr_spectral::GainApplication;
use nr_spp::{MinimumStatistics, NoiseTracker};
use num_complex::Complex32;

pub(super) struct Spectrum {
    pub bins: Vec<Complex32>,
    powers: Vec<f32>,
    current: Vec<f32>,
    noise: Vec<f32>,
    reference: Vec<f32>,
    presence: Vec<f32>,
    shape: Vec<f32>,
    targets: Vec<f32>,
    estimate: Pipeline,
    apply: GainApplication,
    hop: usize,
}

impl Spectrum {
    pub fn new(rate: f32, size: usize, limit: f32) -> Self {
        let hop = size / 4;
        let bins = size / 2 + 1;
        let estimate = Pipeline::new(
            Domain::Spectrum,
            0,
            vec![
                Box::new(MinimumStatistics::new(rate, size, hop, limit)),
                Box::new(NoiseTracker::new(rate, size, hop, limit)),
                Box::new(LogMmse::new(rate, size, hop, limit)),
            ],
        )
        .expect("C-QUAM difference estimate composition");
        Self {
            bins: vec![Complex32::default(); size],
            powers: vec![0.0; bins],
            current: vec![0.0; bins],
            noise: vec![0.0; bins],
            reference: vec![0.0; bins],
            presence: vec![0.0; bins],
            shape: vec![0.0; bins],
            targets: vec![1.0; bins],
            estimate,
            apply: GainApplication::new(rate, size, hop),
            hop,
        }
    }

    pub fn reset(&mut self) {
        self.estimate.reset();
        self.apply.reset();
        self.noise.fill(0.0);
        self.reference.fill(0.0);
        self.presence.fill(0.0);
    }

    pub fn process(
        &mut self,
        qualified: bool,
        active: bool,
        original: OriginalIq<'_>,
        stamp: Stamp,
    ) {
        if !qualified {
            return;
        }
        self.targets.fill(1.0);
        let mut frame = Frame {
            original,
            stamp,
            observations: &mut SignalObservations::default(),
            signal: Signal::Spectrum(SpectralFrame {
                bins: &mut self.bins,
                powers: &mut self.powers,
                noise: &mut self.noise,
                current_powers: &mut self.current,
                reference: &mut self.reference,
                presence: &mut self.presence,
                shape: &mut self.shape,
                targets: &mut self.targets,
                hop: self.hop,
                mode: SpectralMode::Narrow,
            }),
        };
        self.estimate
            .process(&mut frame)
            .expect("C-QUAM difference geometry");
        if !active && let Signal::Spectrum(data) = &mut frame.signal {
            data.targets.fill(1.0);
        }
        self.apply.process(&mut frame);
    }
}
