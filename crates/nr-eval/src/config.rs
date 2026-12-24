use crate::{Result, invalid, noise::NoiseConfig, propagation::PropagationOptions};
use kanade_dsp::{AudioMode, Config, Mode, Options, SquelchMode};
use serde::{Deserialize, Serialize};

pub const AUDIO_RATE: u32 = 48_000;
pub const OFFSET_HZ: f32 = 180_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modulation {
    Wfm,
    Nfm,
    Am,
    Dsb,
    Usb,
    Lsb,
}
impl Modulation {
    pub fn mode(self) -> Mode {
        match self {
            Self::Wfm => Mode::Wfm,
            Self::Nfm => Mode::Nfm,
            Self::Am => Mode::Am,
            Self::Dsb => Mode::Dsb,
            Self::Usb => Mode::Usb,
            Self::Lsb => Mode::Lsb,
        }
    }
    pub fn bandwidth(self) -> f32 {
        match self {
            Self::Wfm => 200_000.0,
            Self::Nfm => 12_500.0,
            Self::Am => 9_000.0,
            Self::Dsb => 6_000.0,
            Self::Usb | Self::Lsb => 2_400.0,
        }
    }
    pub fn working_rate(self) -> u32 {
        if self == Self::Wfm { 300_000 } else { 48_000 }
    }
    pub fn deviation(self) -> f32 {
        if self == Self::Wfm { 75_000.0 } else { 2_500.0 }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channels {
    #[default]
    Auto,
    Mono,
    Stereo,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MonoSource {
    #[default]
    Mix,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pilot {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenerateOptions {
    pub mode: Modulation,
    pub channels: Channels,
    pub mono_source: MonoSource,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub padding_seconds: f64,
    pub iq_rate: u32,
    pub bandwidth_hz: f32,
    pub deviation_hz: f32,
    pub emphasis_us: f32,
    pub pilot: Pilot,
    pub am_depth: f32,
    pub noise: NoiseConfig,
    #[serde(default)]
    pub propagation: PropagationOptions,
    #[serde(default)]
    pub stereo_impairment: Option<crate::stereo::StereoImpairmentOptions>,
}
impl Default for GenerateOptions {
    fn default() -> Self {
        Self::for_mode(Modulation::Wfm)
    }
}
impl GenerateOptions {
    pub fn for_mode(mode: Modulation) -> Self {
        Self {
            mode,
            channels: Channels::Auto,
            mono_source: MonoSource::Mix,
            start_seconds: 0.0,
            duration_seconds: 10.0,
            padding_seconds: 1.0,
            iq_rate: 2_400_000,
            bandwidth_hz: mode.bandwidth(),
            deviation_hz: mode.deviation(),
            emphasis_us: if mode == Modulation::Wfm { 50.0 } else { 0.0 },
            pilot: Pilot::Auto,
            am_depth: 0.8,
            noise: NoiseConfig::default(),
            propagation: PropagationOptions::default(),
            stereo_impairment: None,
        }
    }
    pub fn resolved_channels(&self, source: u16) -> Result<u16> {
        let stereo = match self.channels {
            Channels::Auto => self.mode == Modulation::Wfm && source == 2,
            Channels::Mono => false,
            Channels::Stereo => true,
        };
        if stereo && !matches!(self.mode, Modulation::Wfm | Modulation::Am) {
            return Err(invalid("Stereo requires WFM or AM").into());
        }
        if stereo && self.pilot == Pilot::Off {
            return Err(invalid("Stereo requires a pilot").into());
        }
        if self.stereo_impairment.is_some() && (!stereo || !self.pilot_enabled(2)) {
            return Err(
                invalid("Stereo impairment requires a pilot-bearing stereo transmission").into(),
            );
        }
        Ok(if stereo { 2 } else { 1 })
    }
    pub fn pilot_enabled(&self, channels: u16) -> bool {
        matches!(self.mode, Modulation::Wfm | Modulation::Am)
            && match self.pilot {
                Pilot::Auto => channels == 2,
                Pilot::On => true,
                Pilot::Off => false,
            }
    }
    pub fn receiver(&self, channels: u16) -> Config {
        Config {
            sample_rate: self.iq_rate as f32,
            audio_rate: AUDIO_RATE as f32,
            offset_hz: OFFSET_HZ,
            bandwidth_hz: self.bandwidth_hz,
            mode: self.mode.mode(),
            emphasis_us: self.emphasis_us,
            squelch_dbfs: -120.0,
            options: Options {
                audio_mode: if channels == 1 {
                    AudioMode::Mono
                } else {
                    AudioMode::Auto
                },
                iq_correction: false,
                noise_reduction: false,
                squelch_mode: SquelchMode::Off,
                ..Options::default()
            },
        }
    }
    pub fn validate(&self) -> Result<()> {
        let maximum_rate = self.iq_rate.max(self.mode.working_rate()).max(AUDIO_RATE);
        let frames = (self.duration_seconds + 2.0 * self.padding_seconds) * f64::from(maximum_rate);
        if !frames.is_finite()
            || frames > isize::MAX as f64 / std::mem::size_of::<num_complex::Complex32>() as f64
        {
            return Err(invalid("Generation exceeds addressable sample storage").into());
        }
        if !self.start_seconds.is_finite()
            || self.start_seconds < 0.0
            || !self.duration_seconds.is_finite()
            || self.duration_seconds <= 0.0
            || !self.padding_seconds.is_finite()
            || self.padding_seconds < 0.0
            || !self.deviation_hz.is_finite()
            || self.deviation_hz <= 0.0
            || !self.am_depth.is_finite()
            || !(0.0..=1.0).contains(&self.am_depth)
        {
            return Err(invalid("Invalid generation duration or modulation parameters").into());
        }
        if let Some(x) = &self.stereo_impairment {
            if !matches!(self.mode, Modulation::Wfm | Modulation::Am)
                || self.channels == Channels::Mono
                || self.pilot == Pilot::Off
            {
                return Err(invalid(
                    "Stereo impairment requires a pilot-bearing WFM or AM stereo transmission",
                )
                .into());
            }
            x.validate(self.duration_seconds + 2.0 * self.padding_seconds)?;
        }
        self.receiver(1).validate()?;
        self.noise.validate()?;
        self.propagation.validate(
            self.mode.working_rate(),
            self.duration_seconds + 2.0 * self.padding_seconds,
        )?;
        Ok(())
    }
}
