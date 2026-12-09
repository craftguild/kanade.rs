//! Stateful, platform-independent AM/FM demodulation.
#![forbid(unsafe_code)]
mod audio;
mod filters;
mod fm_mono_noise;
mod fm_noise;
mod noise_reduction;
mod nr_parameters;
mod observations;
mod options;
mod pilot;
mod processing;
mod rf_observations;
mod spectrum;
mod stereo_sidebands;
mod wfm_noise;
pub use observations::{PilotObservation, SidebandDomain, SidebandObservation, SignalObservations};
pub use options::{AudioMode, Options, SquelchMode};
use processing::{IqCorrection, Sideband};

use audio::{Audio, FmStereo};
use filters::{ComplexFir, Decimator, lowpass};
use noise_reduction::NoiseReduction;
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
    phase: f32,
    phase_step: f32,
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
    power: f32,
    stereo: FmStereo,
    audio: Audio,
    spectrum: Spectrum,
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
        Ok(Self {
            config,
            phase: 0.0,
            phase_step: -TAU * config.offset_hz / config.sample_rate,
            correction: IqCorrection::default(),
            noise_reduction: NoiseReduction::new(
                config.mode,
                config.options.noise_reduction,
                rate,
                config.bandwidth_hz,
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
            power: 0.0,
            stereo: FmStereo::new(rate),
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
            ),
            spectrum: Spectrum::default(),
        })
    }
    pub fn configure(&mut self, config: Config) -> Result<(), ConfigError> {
        *self = Self::new(config)?;
        Ok(())
    }
    pub fn process(&mut self, iq: &[u8]) -> Result<Vec<f32>, ConfigError> {
        if !iq.len().is_multiple_of(2) {
            return Err(ConfigError);
        }
        let mut output = Vec::with_capacity(
            (iq.len() as f32 * self.config.audio_rate / self.config.sample_rate) as usize + 4,
        );
        for pair in iq.chunks_exact(2) {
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
            let (sin, cos) = self.phase.sin_cos();
            self.phase = (self.phase + self.phase_step).rem_euclid(TAU);
            let mixed = raw * Complex32::new(cos, sin);
            if let Some(sample) = self.decimator.push(mixed) {
                self.demodulate(sample, &mut output);
            }
        }
        Ok(output)
    }
    fn demodulate(&mut self, sample: Complex32, output: &mut Vec<f32>) {
        let sample = if let Some(filter) = &mut self.sideband {
            filter.push(sample)
        } else {
            self.channel.push(sample, true)
        };
        let sample = self.noise_reduction.iq(sample);
        self.power += 0.001 * (sample.norm_sqr() - self.power);
        let audio = if self.config.mode == Mode::Am {
            let envelope = sample.norm();
            self.am_dc += 0.001 * (envelope - self.am_dc);
            [envelope - self.am_dc; 2]
        } else if self.config.mode.is_fm() {
            let product = sample * self.previous.conj();
            let mpx = product.arg() * self.decimator.rate
                / (TAU
                    * if self.config.mode == Mode::Nfm {
                        5000.0
                    } else {
                        75_000.0
                    });
            self.previous = sample;
            // Carrier detuning becomes DC after phase discrimination. Remove
            // it before stereo decoding, audio playback and RMS metering.
            self.fm_dc += self.fm_dc_alpha * (mpx - self.fm_dc);
            let mpx = mpx - self.fm_dc;
            let alpha = 1.0
                - (-TAU
                    * if self.config.mode == Mode::Nfm {
                        3500.0
                    } else {
                        60_000.0
                    }
                    / self.decimator.rate)
                    .exp();
            self.noise_low += alpha * (mpx - self.noise_low);
            self.noise_power += 0.001 * ((mpx - self.noise_low).powi(2) - self.noise_power);
            let mpx = self.noise_reduction.multiplex(mpx);
            if self.config.mode.is_wfm() {
                self.stereo.push(
                    mpx,
                    self.config.options.audio_mode,
                    self.noise_reduction.delayed_pilot(),
                )
            } else {
                [mpx; 2]
            }
        } else if self.config.mode == Mode::Raw {
            [sample.re, sample.im]
        } else if self.config.mode == Mode::Cw {
            self.bfo = (self.bfo + TAU * 700.0 / self.decimator.rate).rem_euclid(TAU);
            [(sample * Complex32::from_polar(1.0, self.bfo)).re; 2]
        } else if self.config.mode == Mode::Dsb {
            let rotated = sample * Complex32::from_polar(1.0, -self.costas);
            self.costas = (self.costas + 0.005 * (rotated * rotated).arg() * 0.5).rem_euclid(TAU);
            [rotated.re; 2]
        } else {
            [sample.re; 2]
        };
        let mute = match self.config.options.squelch_mode {
            SquelchMode::Off => false,
            SquelchMode::Power => self.signal_dbfs() < self.config.squelch_dbfs,
            SquelchMode::Noise => {
                10.0 * self.noise_power.max(1e-12).log10() > self.config.squelch_dbfs
            }
        };
        self.audio.push(audio, mute, output);
    }
    pub fn spectrum(&mut self) -> Vec<f32> {
        self.spectrum.bins()
    }
    pub fn stereo_locked(&self) -> bool {
        self.stereo.locked
    }
    pub fn signal_observations(&self) -> SignalObservations {
        self.noise_reduction.observations()
    }
    pub fn signal_dbfs(&self) -> f32 {
        10.0 * self.power.max(1e-12).log10()
    }
}
