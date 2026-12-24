//! Receiver-specific composition. Independent methods know no device or UI.
use crate::{AudioMode, Mode};
use nr_core::{
    Domain, Frame, OriginalIq, Pipeline, Signal, SignalObservations, SpectralMode, Stage, Stamp,
};
use nr_cross_spectrum::SidebandEvidence;
use nr_fm_physics::FmModel;
use nr_impulse::ImpulseBlanker;
use nr_spectral::{Band, GainApplication, MultiplexFilter, PilotStage, RfObserver, Stft};
use num_complex::Complex32;
use std::f32::consts::PI;
use us6738610b1::NoiseDetector;

const WFM_SIDE_START_HZ: f32 = 23_000.0;
const WFM_SIDE_END_HZ: f32 = 53_000.0;
const WFM_DIFFERENCE_CARRIER_HZ: f32 = 38_000.0;
const STANDARD_SIDE_TARGET_FLOOR: f32 = 0.18;
const WFM_TREBLE_RECOVERY_DB: f32 = 1.0;
pub(crate) const WFM_MPX_WINDOW: usize = 4096;

pub struct NoiseReduction {
    iq: Pipeline,
    mpx: Pipeline,
    observations: SignalObservations,
    position: u64,
    rate: f32,
}

fn spectral(rate: f32, size: usize, mode: SpectralMode, band: Band, audio_mode: AudioMode) -> Stft {
    let hop = size / 4;
    let mut stages: Vec<Box<dyn Stage>> = vec![Box::new(FmModel::new(rate, size, hop, mode))];
    if mode == SpectralMode::WideSide {
        stages.push(Box::new(SidebandEvidence::new(rate, size, hop)));
        stages.push(Box::new(SideGate::new(rate, size, audio_mode)));
        stages.push(Box::new(GainApplication::new(rate, size, hop)));
    }
    let pipeline = Pipeline::new(Domain::Spectrum, 0, stages).expect("Static spectral composition");
    Stft::new(rate, size, mode, band, pipeline)
}

impl NoiseReduction {
    pub fn new(
        mode: Mode,
        enabled: bool,
        rate: f32,
        bandwidth: f32,
        audio_mode: AudioMode,
    ) -> Self {
        let mut iq: Vec<Box<dyn Stage>> = Vec::new();
        let mut mpx: Vec<Box<dyn Stage>> = Vec::new();
        if enabled && !mode.is_fm() && mode != Mode::Raw {
            let width = bandwidth
                * if matches!(mode, Mode::Usb | Mode::Lsb) {
                    1.0
                } else {
                    0.5
                };
            iq.push(Box::new(RfObserver::new(rate, width)));
            iq.push(Box::<ImpulseBlanker>::default());
        }
        if mode.is_wfm() {
            mpx.push(Box::new(PilotStage::new(rate)));
            if enabled {
                mpx.push(Box::new(NoiseDetector::new(rate)));
                let main = spectral(
                    rate,
                    WFM_MPX_WINDOW,
                    SpectralMode::WideMain,
                    Band::Below(WFM_SIDE_START_HZ),
                    audio_mode,
                );
                let side = spectral(
                    rate,
                    512,
                    SpectralMode::WideSide,
                    Band::Above(WFM_SIDE_START_HZ),
                    audio_mode,
                );
                mpx.push(Box::new(MultiplexFilter::new(main, Some(side))));
            }
        }
        Self {
            iq: Pipeline::new(Domain::Complex, 0, iq).expect("Static complex composition"),
            mpx: Pipeline::new(Domain::Multiplex, 0, mpx).expect("Static multiplex composition"),
            observations: SignalObservations::default(),
            position: 0,
            rate,
        }
    }

    pub fn iq(&mut self, mut sample: Complex32, original: OriginalIq<'_>, epoch: u64) -> Complex32 {
        self.position += 1;
        self.observations.input_power = sample.norm_sqr();
        self.iq
            .process(&mut Frame {
                original,
                stamp: Stamp {
                    epoch,
                    end_sample: self.position,
                    rate: self.rate,
                    delay_samples: 0,
                },
                signal: Signal::Complex(std::slice::from_mut(&mut sample)),
                observations: &mut self.observations,
            })
            .expect("Complex input domain");
        sample
    }

    pub fn multiplex(&mut self, mut sample: f32, original: OriginalIq<'_>, epoch: u64) -> f32 {
        self.mpx
            .process(&mut Frame {
                original,
                stamp: Stamp {
                    epoch,
                    end_sample: self.position,
                    rate: self.rate,
                    delay_samples: 0,
                },
                signal: Signal::Multiplex(std::slice::from_mut(&mut sample)),
                observations: &mut self.observations,
            })
            .expect("Multiplex input domain");
        sample
    }

    pub fn stamp(&self, epoch: u64) -> Stamp {
        Stamp {
            epoch,
            end_sample: self.position,
            rate: self.rate,
            delay_samples: 0,
        }
    }

    pub fn observations(&self) -> SignalObservations {
        self.observations
    }
    pub fn delayed_pilot(&self) -> Option<nr_core::PilotObservation> {
        self.observations.delayed_pilot
    }
}

struct SideGate {
    mono: bool,
    standard_bins: std::ops::Range<usize>,
    treble_recovery: Vec<f32>,
}

impl SideGate {
    fn new(rate: f32, size: usize, audio_mode: AudioMode) -> Self {
        let treble_recovery = (0..=size / 2)
            .map(|bin| {
                let audio_hz = (bin as f32 * rate / size as f32 - WFM_DIFFERENCE_CARRIER_HZ).abs();
                let ramp = |fraction: f32| 0.5 - 0.5 * (PI * fraction.clamp(0.0, 1.0)).cos();
                let lower = ramp((audio_hz - 3500.0) / 2000.0);
                let upper = ramp((15_500.0 - audio_hz) / 1000.0);
                10.0_f32.powf(WFM_TREBLE_RECOVERY_DB * lower * upper / 20.0)
            })
            .collect();
        Self {
            mono: audio_mode == AudioMode::Mono,
            standard_bins: wfm_sideband_bins(rate, size),
            treble_recovery,
        }
    }
}

fn wfm_sideband_bins(rate: f32, size: usize) -> std::ops::Range<usize> {
    let count = size / 2 + 1;
    let hz = |bin: usize| bin as f32 * rate / size as f32;
    let first = (0..count)
        .find(|&bin| hz(bin) >= WFM_SIDE_START_HZ)
        .unwrap_or(count);
    let end = (first..count)
        .find(|&bin| hz(bin) > WFM_SIDE_END_HZ)
        .unwrap_or(count);
    first..end
}

impl Stage for SideGate {
    fn specification(&self) -> nr_core::Specification {
        nr_core::Specification {
            id: "stereo-application-gate",
            domain: Domain::Spectrum,
            requires: nr_core::TARGETS,
            provides: nr_core::TARGETS,
            invalidates: 0,
        }
    }
    fn process(&mut self, frame: &mut Frame<'_>) {
        let Signal::Spectrum(data) = &mut frame.signal else {
            return;
        };
        let enabled = !self.mono && frame.observations.pilot.is_some_and(|p| p.locked);
        if !enabled {
            data.targets.fill(1.0);
        } else {
            for target in &mut data.targets[self.standard_bins.clone()] {
                *target = target.max(STANDARD_SIDE_TARGET_FLOOR);
            }
            for (target, recovery) in data.targets.iter_mut().zip(&self.treble_recovery) {
                *target = (*target * recovery).min(1.0);
            }
        }
    }
    fn reset(&mut self) {}
}

#[cfg(test)]
mod tests;
