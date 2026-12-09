use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Error(pub String);

impl From<rtlsdr_nusb::Error> for Error {
    fn from(error: rtlsdr_nusb::Error) -> Self {
        Self(format!("USB: {error}"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub serial: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rf {
    pub center_hz: u32,
    pub sample_rate_hz: u32,
    pub gain_db: Option<f64>,
    pub ppm: i32,
}

impl Default for Rf {
    fn default() -> Self {
        Self {
            center_hz: 80_500_000,
            sample_rate_hz: 2_000_000,
            gain_db: None,
            ppm: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Capabilities {
    pub tuner_agc: Option<bool>,
    pub max_sample_rate_hz: Option<u32>,
}

impl Rf {
    pub fn validate(self) -> Result<Self, Error> {
        if !(100_000..=1_766_000_000).contains(&self.center_hz)
            || !(900_001..=2_400_000).contains(&self.sample_rate_hz)
            || !(-200..=200).contains(&self.ppm)
            || self
                .gain_db
                .is_some_and(|g| !g.is_finite() || !(0.0..=49.6).contains(&g))
        {
            return Err(Error(
                "RF configuration is outside the supported range".into(),
            ));
        }
        Ok(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Disconnected,
    Connecting,
    Ready,
    Receiving,
    Suspended,
    Configuring,
    Stopping,
    Error,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Disconnected => "disconnected",
            Self::Connecting => "connecting",
            Self::Ready => "ready",
            Self::Receiving => "receiving",
            Self::Suspended => "suspended",
            Self::Configuring => "configuring",
            Self::Stopping => "stopping",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Transition {
    pub id: i32,
    pub from: Option<String>,
    pub to: String,
    pub at: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub revision: i32,
    pub controller: bool,
    pub recording_locked: bool,
    pub suspension_reason: Option<String>,
    pub subscriber_count: u32,
    pub tuning_min_hz: u32,
    pub tuning_max_hz: u32,
    pub capabilities: Capabilities,
    pub stream_id: String,
    pub state: State,
    pub generation: u32,
    pub rf: Rf,
    pub error: Option<String>,
    pub tuner: String,
    pub supports_hf: bool,
    pub received_bytes: u64,
    pub dropped_blocks: u64,
    pub history: VecDeque<Transition>,
    next_transition: i32,
}

impl Snapshot {
    pub fn new(stream_id: String) -> Self {
        let mut value = Self {
            revision: 0,
            controller: false,
            recording_locked: false,
            suspension_reason: None,
            subscriber_count: 0,
            tuning_min_hz: 100_000,
            tuning_max_hz: 1_766_000_000,
            capabilities: Capabilities::default(),
            stream_id,
            state: State::Disconnected,
            generation: 0,
            rf: Rf::default(),
            error: None,
            tuner: String::new(),
            supports_hf: false,
            received_bytes: 0,
            dropped_blocks: 0,
            history: VecDeque::new(),
            next_transition: 1,
        };
        value.append(None, "session_created");
        value
    }
    pub fn transition(&mut self, next: State, reason: &str) {
        if self.state == next {
            return;
        }
        let previous = self.state.name().to_owned();
        self.state = next;
        self.append(Some(previous), reason);
        tracing::info!(state = next.name(), reason, "receiver transition");
    }
    fn append(&mut self, previous: Option<String>, reason: &str) {
        if self.history.len() == 128 {
            self.history.pop_front();
        }
        self.history.push_back(Transition {
            id: self.next_transition,
            from: previous,
            to: self.state.name().into(),
            at: chrono::Utc::now().to_rfc3339(),
            reason: reason.into(),
        });
        self.next_transition += 1;
    }
}
