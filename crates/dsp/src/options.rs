use serde::{Deserialize, Serialize};

/// Output policy; observations and carrier tracking remain independent of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioMode {
    #[default]
    Auto,
    Mono,
    ForceStereo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SquelchMode {
    Off,
    #[default]
    Power,
    Noise,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub audio_mode: AudioMode,
    pub decimation: u32,
    pub iq_correction: bool,
    pub invert_iq: bool,
    pub noise_reduction: bool,
    pub high_pass: f32,
    pub low_pass: f32,
    pub squelch_mode: SquelchMode,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            audio_mode: AudioMode::Auto,
            decimation: 0,
            iq_correction: true,
            invert_iq: false,
            noise_reduction: false,
            high_pass: 0.0,
            low_pass: 0.0,
            squelch_mode: SquelchMode::Power,
        }
    }
}
