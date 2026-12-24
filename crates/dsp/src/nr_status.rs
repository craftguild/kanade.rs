//! Receiver-local NR application decisions, separate from raw observations.
use serde::Serialize;
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum NrApplication {
    Disabled,
    Raw,
    WarmingUp,
    MonoOutput,
    Unsynchronized,
    Active,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct NrStatus {
    pub main: NrApplication,
    pub side: NrApplication,
    pub delay_seconds: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct NrTransition {
    pub sequence: u64,
    pub epoch: u64,
    pub input_sample: u64,
    pub previous: Option<NrStatus>,
    pub current: NrStatus,
}
pub(crate) struct NrDiagnostics {
    current: NrStatus,
    history: VecDeque<NrTransition>,
    sequence: u64,
}
impl NrDiagnostics {
    pub fn new(status: NrStatus) -> Self {
        let mut value = Self {
            current: status,
            history: VecDeque::new(),
            sequence: 0,
        };
        value.reset(0);
        value
    }
    pub fn reset(&mut self, epoch: u64) {
        self.history.clear();
        self.sequence = 0;
        self.history.push_back(NrTransition {
            sequence: 0,
            epoch,
            input_sample: 0,
            previous: None,
            current: self.current,
        });
    }
    pub fn update(&mut self, status: NrStatus, epoch: u64, sample: u64) {
        if self.current == status {
            return;
        }
        self.sequence += 1;
        if self.history.len() == 128 {
            self.history.pop_front();
        }
        self.history.push_back(NrTransition {
            sequence: self.sequence,
            epoch,
            input_sample: sample,
            previous: Some(self.current),
            current: status,
        });
        self.current = status;
    }
    pub fn status(&self) -> NrStatus {
        self.current
    }
    pub fn history(&self) -> impl Iterator<Item = &NrTransition> {
        self.history.iter()
    }
}

#[cfg(test)]
mod tests;
