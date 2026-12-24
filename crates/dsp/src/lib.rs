//! Stateful, platform-independent AM/FM demodulation.
#![forbid(unsafe_code)]
mod am_stereo;
mod audio;
mod baseband_nr;
mod demodulation;
mod filters;
mod main_nr;
mod mixer;
mod nr;
mod nr_status;
mod options;
mod processing;
mod spectrum;
mod wfm_nr;
pub use am_stereo::AmStereoObservation;
pub use nr_core::{
    AudioNoisePrior, AudioNrContext, NoiseModelObservation, PilotObservation,
    QuadratureObservation, QuadratureStatus, SidebandDomain, SidebandObservation,
    SignalObservations,
};
pub use nr_status::{NrApplication, NrStatus, NrTransition};
pub use options::{AudioMode, Options, SquelchMode};
use processing::{IqCorrection, Sideband};

use audio::{Audio, FmStereo};
use filters::{ComplexFir, Decimator, lowpass};
use mixer::Mixer;
use nr::NoiseReduction;
use nr_core::OriginalIq;
use num_complex::Complex32;
pub use spectrum::{FFT_SIZE, Spectrum};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Am,
    Wfm,
    Nfm,
    Dsb,
    Usb,
    Lsb,
    Cw,
    Raw,
}
impl Mode {
    pub fn is_fm(self) -> bool {
        matches!(self, Self::Wfm | Self::Nfm)
    }
    pub fn is_wfm(self) -> bool {
        matches!(self, Self::Wfm)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub sample_rate: f32,
    pub audio_rate: f32,
    pub offset_hz: f32,
    pub bandwidth_hz: f32,
    pub mode: Mode,
    pub emphasis_us: f32,
    pub squelch_dbfs: f32,
    pub options: Options,
}

#[derive(Debug, thiserror::Error)]
#[error("Invalid DSP configuration")]
pub struct ConfigError;

impl Config {
    pub fn validate(&self) -> Result<(), ConfigError> {
        let finite = [
            self.sample_rate,
            self.audio_rate,
            self.offset_hz,
            self.bandwidth_hz,
            self.emphasis_us,
            self.squelch_dbfs,
        ]
        .iter()
        .all(|x| x.is_finite());
        let max_bandwidth = if self.mode.is_wfm() || self.mode == Mode::Raw {
            220_000.0
        } else {
            32_000.0
        };
        let factor = self.options.decimation;
        let required_rate = if self.mode.is_wfm() {
            256_000.0
        } else {
            (self.bandwidth_hz * 2.2).max(16_000.0)
        };
        if !finite
            || !(900_001.0..=2_400_000.0).contains(&self.sample_rate)
            || !(32_000.0..=192_000.0).contains(&self.audio_rate)
            || !(100.0..=max_bandwidth).contains(&self.bandwidth_hz)
            || (matches!(self.mode, Mode::Usb | Mode::Lsb) && self.bandwidth_hz <= 200.0)
            || (factor != 0
                && (!factor.is_power_of_two()
                    || self.sample_rate / (factor as f32) < required_rate))
            || !self.options.high_pass.is_finite()
            || !self.options.low_pass.is_finite()
            || !(0.0..=self.audio_rate * 0.45).contains(&self.options.high_pass)
            || !(0.0..=self.audio_rate * 0.45).contains(&self.options.low_pass)
            || (self.options.low_pass > 0.0 && self.options.high_pass >= self.options.low_pass)
            || self.offset_hz.abs() + self.bandwidth_hz / 2.0 > self.sample_rate * 0.45
            || ![0.0, 50.0, 75.0].contains(&self.emphasis_us)
            || !(-120.0..=0.0).contains(&self.squelch_dbfs)
            || (self.options.squelch_mode == SquelchMode::Noise && !self.mode.is_fm())
        {
            return Err(ConfigError);
        }
        Ok(())
    }
}

pub struct Receiver {
    config: Config,
    mixer: Mixer,
    correction: IqCorrection,
    noise_reduction: NoiseReduction,
    sideband: Option<Sideband>,
    bfo: f32,
    costas: f32,
    noise_low: f32,
    noise_power: f32,
    decimator: Decimator,
    channel: ComplexFir,
    previous: Complex32,
    am_dc: f32,
    fm_dc: f32,
    fm_dc_alpha: f32,
    fm_noise_alpha: f32,
    power: f32,
    stereo: FmStereo,
    am_stereo: am_stereo::AmStereo,
    audio: Audio,
    spectrum: Spectrum,
    source_position: u64,
    epoch: u64,
    baseband_nr: Option<baseband_nr::BasebandNr>,
    nr_diagnostics: nr_status::NrDiagnostics,
}

impl Receiver {
    pub fn new(config: Config) -> Result<Self, ConfigError> {
        config.validate()?;
        let am = !config.mode.is_fm();
        let target = if config.options.decimation != 0 {
            config.sample_rate / config.options.decimation as f32
        } else if config.mode.is_wfm() {
            256_000.0
        } else {
            (config.bandwidth_hz * 2.2).max(32_000.0)
        };
        let decimator = Decimator::new(config.sample_rate, target);
        let rate = decimator.rate;
        let restore_wfm = config.mode.is_wfm()
            && config.options.noise_reduction
            && config.options.audio_mode != AudioMode::Mono;
        Ok(Self {
            config,
            mixer: Mixer::new(config.offset_hz, config.sample_rate),
            correction: IqCorrection::default(),
            noise_reduction: NoiseReduction::new(
                config.mode,
                config.options.noise_reduction,
                rate,
                config.bandwidth_hz,
                config.options.audio_mode,
            ),
            sideband: if matches!(config.mode, Mode::Usb | Mode::Lsb) {
                Some(Sideband::new(
                    rate,
                    config.bandwidth_hz,
                    config.mode == Mode::Usb,
                ))
            } else {
                None
            },
            bfo: 0.0,
            costas: 0.0,
            noise_low: 0.0,
            noise_power: 0.0,
            decimator,
            channel: ComplexFir::new(lowpass(127, config.bandwidth_hz / 2.0, rate)),
            previous: Complex32::new(1.0, 0.0),
            am_dc: 0.0,
            fm_dc: 0.0,
            fm_dc_alpha: 1.0 - (-TAU * 5.0 / rate).exp(),
            fm_noise_alpha: 1.0
                - (-TAU
                    * if config.mode == Mode::Nfm {
                        3500.0
                    } else {
                        60_000.0
                    }
                    / rate)
                    .exp(),
            power: 0.0,
            stereo: FmStereo::new(rate, restore_wfm.then_some(nr::WFM_MPX_WINDOW)),
            am_stereo: am_stereo::AmStereo::new(rate),
            audio: Audio::new(
                rate,
                config.audio_rate,
                if am {
                    (config.bandwidth_hz
                        * if matches!(config.mode, Mode::Usb | Mode::Lsb) {
                            1.0
                        } else {
                            0.45
                        })
                    .clamp(1200.0, 15_000.0)
                } else if config.mode == Mode::Nfm {
                    3200.0
                } else {
                    15_000.0
                },
                if am { 0.0 } else { config.emphasis_us },
                am && config.mode != Mode::Raw,
            )
            .with_filters(
                config.audio_rate,
                config.options.high_pass,
                config.options.low_pass,
            )
            .with_wfm_restoration(restore_wfm)
            .with_nr(
                config.options.noise_reduction && config.mode != Mode::Raw,
                if !config.options.noise_reduction {
                    0
                } else if config.mode == Mode::Wfm {
                    nr::WFM_MPX_WINDOW
                } else if config.mode == Mode::Am {
                    baseband_nr::BasebandNr::window_size(rate)
                } else {
                    0
                },
            ),
            spectrum: Spectrum::default(),
            source_position: 0,
            epoch: 0,
            baseband_nr: (config.options.noise_reduction && config.mode == Mode::Am).then(|| {
                let limit = (config.bandwidth_hz * 0.45)
                    .clamp(1200.0, 15_000.0)
                    .min(rate * 0.45)
                    .min(config.audio_rate * 0.45);
                baseband_nr::BasebandNr::new(rate, limit)
            }),
            nr_diagnostics: nr_status::NrDiagnostics::new(NrStatus {
                main: if !config.options.noise_reduction {
                    NrApplication::Disabled
                } else if config.mode == Mode::Raw {
                    NrApplication::Raw
                } else {
                    NrApplication::WarmingUp
                },
                side: if !config.options.noise_reduction {
                    NrApplication::Disabled
                } else if config.mode == Mode::Raw {
                    NrApplication::Raw
                } else if config.options.audio_mode == AudioMode::Mono {
                    NrApplication::MonoOutput
                } else {
                    NrApplication::Unsynchronized
                },
                delay_seconds: 0.0,
            }),
        })
    }
    pub fn configure(&mut self, config: Config) -> Result<(), ConfigError> {
        let mut next = Self::new(config)?;
        next.epoch = self.epoch.wrapping_add(1);
        next.nr_diagnostics.reset(next.epoch);
        *self = next;
        Ok(())
    }
    pub fn process(&mut self, iq: &[u8]) -> Result<Vec<f32>, ConfigError> {
        if !iq.len().is_multiple_of(2) {
            return Err(ConfigError);
        }
        let mut output = Vec::with_capacity(
            (iq.len() as f32 * self.config.audio_rate / self.config.sample_rate) as usize + 4,
        );
        let first_sample = self.source_position;
        for (index, pair) in iq.chunks_exact(2).enumerate() {
            self.source_position += 1;
            let mut raw = Complex32::new(
                (pair[0] as f32 - 127.5) / 127.5,
                (pair[1] as f32 - 127.5) / 127.5,
            );
            if self.config.options.invert_iq {
                raw = Complex32::new(raw.im, raw.re);
            }
            if self.config.options.iq_correction {
                raw = self.correction.push(raw);
            }
            self.spectrum.push(raw);
            let mixed = self.mixer.push(raw);
            if let Some(sample) = self.decimator.push(mixed) {
                let original = OriginalIq {
                    bytes: &iq[..(index + 1) * 2],
                    rate: self.config.sample_rate,
                    first_sample,
                };
                self.demodulate(sample, original, &mut output);
            }
        }
        Ok(output)
    }
    pub fn nr_status(&self) -> NrStatus {
        self.nr_diagnostics.status()
    }
    pub fn nr_transitions(&self) -> impl Iterator<Item = &NrTransition> {
        self.nr_diagnostics.history()
    }
    pub fn spectrum(&mut self) -> Vec<f32> {
        self.spectrum.bins()
    }
    pub fn stereo_locked(&self) -> bool {
        if self.config.mode == Mode::Am {
            self.am_stereo.audible(self.config.options.audio_mode)
        } else {
            self.stereo.locked
        }
    }
    pub fn am_stereo_observation(&self) -> Option<AmStereoObservation> {
        (self.config.mode == Mode::Am).then(|| self.am_stereo.observation())
    }
    pub fn signal_observations(&self) -> SignalObservations {
        SignalObservations {
            audio: self.audio.context(),
            ..self.noise_reduction.observations()
        }
    }
    pub fn signal_dbfs(&self) -> f32 {
        10.0 * self.power.max(1e-12).log10()
    }
}
