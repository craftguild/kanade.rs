use crate::{Error, RecordingFormat, Result};
use kanade_dsp::{AudioMode, Config, Mode, Options, SquelchMode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Hardware {
    pub gain_db: Option<f64>,
    pub ppm: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tuning {
    pub frequency: u32,
    pub mode: String,
    pub bandwidth: u32,
    pub emphasis: u32,
    pub squelch: f32,
    pub squelch_mode: String,
    #[serde(alias = "stereo", deserialize_with = "deserialize_audio_mode")]
    pub audio_mode: AudioMode,
    pub noise_reduction: bool,
    pub high_pass: f32,
    pub low_pass: f32,
    #[serde(default)]
    pub decimation: u32,
    pub iq_correction: bool,
    pub invert_iq: bool,
}

fn deserialize_audio_mode<'de, D>(deserializer: D) -> std::result::Result<AudioMode, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum SavedAudioMode {
        Current(AudioMode),
        Stereo(bool),
    }
    Ok(match SavedAudioMode::deserialize(deserializer)? {
        SavedAudioMode::Current(mode) => mode,
        SavedAudioMode::Stereo(true) => AudioMode::Auto,
        SavedAudioMode::Stereo(false) => AudioMode::Mono,
    })
}

impl Tuning {
    pub fn config(&self, rate: u32, center: u32) -> Result<Config> {
        let mode = match self.mode.as_str() {
            "wfm" => Mode::Wfm,
            "nfm" => Mode::Nfm,
            "am" => Mode::Am,
            "dsb" => Mode::Dsb,
            "usb" => Mode::Usb,
            "lsb" => Mode::Lsb,
            "cw" => Mode::Cw,
            "raw" => Mode::Raw,
            _ => return Err(Error("Unknown demodulation".into())),
        };
        let squelch_mode = match self.squelch_mode.as_str() {
            "off" => SquelchMode::Off,
            "power" => SquelchMode::Power,
            "noise" => SquelchMode::Noise,
            _ => return Err(Error("Unknown squelch mode".into())),
        };
        let config = Config {
            sample_rate: rate as f32,
            audio_rate: 48_000.,
            offset_hz: (self.frequency as i64 - center as i64) as f32,
            bandwidth_hz: self.bandwidth as f32,
            mode,
            emphasis_us: self.emphasis as f32,
            squelch_dbfs: self.squelch,
            options: Options {
                audio_mode: self.audio_mode,
                decimation: self.decimation,
                iq_correction: self.iq_correction,
                invert_iq: self.invert_iq,
                noise_reduction: self.noise_reduction,
                high_pass: self.high_pass,
                low_pass: self.low_pass,
                squelch_mode,
            },
        };
        config.validate().map_err(|e| Error(e.to_string()))?;
        Ok(config)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Encoding {
    pub format: RecordingFormat,
    pub bitrate_mode: String,
    pub bitrate: u32,
    pub quality: u8,
    pub compression: u8,
}
impl Default for Encoding {
    fn default() -> Self {
        Self {
            format: RecordingFormat::Wav,
            bitrate_mode: "vbr".into(),
            bitrate: 192,
            quality: 2,
            compression: 5,
        }
    }
}
impl Encoding {
    pub fn validate(&self) -> Result<()> {
        if !["cbr", "abr", "vbr"].contains(&self.bitrate_mode.as_str())
            || ![64, 96, 128, 160, 192, 256, 320].contains(&self.bitrate)
            || self.quality > 9
            || self.compression > 8
        {
            return Err(Error("Invalid recording format settings".into()));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordRequest {
    pub device_id: String,
    pub device_name: String,
    pub tuning: Tuning,
    pub source: Hardware,
    pub encoding: Encoding,
}
impl RecordRequest {
    pub fn validate(&self) -> Result<()> {
        if self.device_id.is_empty()
            || self.device_id.len() > 256
            || self.device_name.len() > 256
            || !(100_000..=1_766_000_000).contains(&self.tuning.frequency)
            || !(-200..=200).contains(&self.source.ppm)
            || self
                .source
                .gain_db
                .is_some_and(|g| !g.is_finite() || !(0.0..=49.6).contains(&g))
        {
            return Err(Error("Invalid recording receiver settings".into()));
        }
        self.tuning.config(2_400_000, self.tuning.frequency)?;
        self.encoding.validate()
    }
    pub fn edges(&self) -> (f64, f64) {
        let f = self.tuning.frequency as f64;
        let half = self.tuning.bandwidth as f64 / 2.;
        (f - half, f + half)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarSpec {
    pub start: String,
    pub frequency: String,
    pub interval: u32,
    pub weekdays: Vec<String>,
    pub month_day: Option<i32>,
    pub nth: Option<i32>,
    pub until: Option<String>,
    pub duration_minutes: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScheduleInput {
    #[serde(default)]
    pub request_id: Option<String>,
    pub name: String,
    pub request: RecordRequest,
    pub calendar: CalendarSpec,
    pub revision: Option<i32>,
}
impl ScheduleInput {
    pub fn validate_calendar_update(&self, previous: &Self) -> Result<()> {
        if self.name != previous.name
            || self.request_id != previous.request_id
            || self.request != previous.request
        {
            return Err(Error("Only recording dates and recurrence can be changed; create a new schedule to use different reception or format settings".into()));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub revision: i32,
    pub name: String,
    pub status: String,
    pub input: ScheduleInput,
    pub event: serde_json::Value,
    pub created_at: i64,
    pub checked_until: i64,
    pub error: Option<String>,
    pub last_ended_at: Option<i64>,
    pub recording: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: String,
    pub client_request_id: Option<String>,
    pub schedule_id: Option<String>,
    pub schedule_name: Option<String>,
    pub request: RecordRequest,
    pub state: String,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub planned_end: Option<i64>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub error: Option<String>,
    pub id: String,
    pub run_id: String,
    pub started_at: i64,
    pub frequency: u32,
    pub duration: f64,
    pub bytes: i64,
    pub device_name: String,
    pub schedule_name: Option<String>,
    pub format: RecordingFormat,
    pub state: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub page: u64,
}
