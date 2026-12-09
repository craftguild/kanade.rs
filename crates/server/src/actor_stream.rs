use super::Actor;
use crate::{
    domain::{Error, State},
    iq_pool::Phase,
};
use kanade_protocol::{DISCONTINUITY, Header};
use std::sync::{Arc, atomic::Ordering};
use tokio::time::Instant;

impl Actor {
    pub(super) fn capture(&mut self, bytes: Vec<u8>) -> Result<(), Error> {
        self.last_samples = Instant::now();
        if self.locked() {
            let block = kanade_recording::CaptureBlock {
                data: Arc::new(bytes.clone()),
                sample_rate: self.rf.sample_rate_hz,
                center_hz: self.rf.center_hz,
                generation: self.generation,
            };
            for member in self.members.values_mut().filter(|m| m.recording) {
                if let Some(sink) = &member.capture
                    && let Err(error) = sink.try_send(block.clone())
                {
                    let reason = match error {
                        tokio::sync::mpsc::error::TrySendError::Full(_) => "full",
                        tokio::sync::mpsc::error::TrySendError::Closed(_) => "closed",
                    };
                    member.capture = None;
                    tracing::error!(reason, "recording capture queue overflowed or closed");
                }
            }
        }
        for (id, member) in &self.members {
            if member.active
                && !member.suspended
                && !member.recording
                && let Ok(session) = self.session(id)
            {
                session
                    .received
                    .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            }
        }
        let before = self.pool.phase();
        let dropped = self.pool.push(bytes, Instant::now())?;
        if dropped > 0 {
            for (id, member) in &self.members {
                if member.active
                    && !member.suspended
                    && !member.recording
                    && let Ok(session) = self.session(id)
                {
                    session.dropped.fetch_add(dropped as u64, Ordering::Relaxed);
                }
            }
            tracing::warn!(dropped_blocks = dropped, "IQ pool discarded oldest samples");
        }
        self.pool_transition(before, "buffer_filled", false);
        Ok(())
    }
    pub(super) fn deliver(&mut self) {
        let before = self.pool.phase();
        let delivery = self.pool.take(Instant::now());
        self.pool_transition(before, "delivery_underrun", false);
        if let Some(delivery) = delivery {
            let header = Header {
                flags: if delivery.discontinuity {
                    DISCONTINUITY
                } else {
                    0
                },
                generation: self.generation,
                sample_rate: self.rf.sample_rate_hz,
                center_hz: self.rf.center_hz as u64,
                sequence: self.sequence,
            };
            self.sequence += 1;
            if let Ok(frame) = header.encode(&delivery.bytes) {
                let frame = Arc::new(frame);
                for (id, member) in &self.members {
                    if member.active
                        && !member.suspended
                        && !member.recording
                        && let Ok(session) = self.session(id)
                    {
                        let _ = session.iq.send(frame.clone());
                    }
                }
            }
        }
    }
    pub(super) fn reset_pool(&mut self, running: bool, reason: &'static str) {
        let before = self.pool.phase();
        self.pool_generation = self.generation;
        self.pool.reset(self.rf.sample_rate_hz, running);
        self.pool_transition(before, reason, running);
    }
    fn pool_transition(&mut self, before: Phase, reason: &'static str, reset: bool) {
        if before == self.pool.phase() && !reset {
            return;
        }
        self.buffer_event += 1;
        tracing::info!(buffer_event = self.buffer_event, generation = self.pool_generation, from = ?before, to = ?self.pool.phase(), reason, buffered_ms = self.pool.buffered_ms(), "IQ pool transition");
    }
    pub(super) async fn fail(&mut self, error: Error) {
        tracing::warn!(%error, "receiver failed");
        let ids: Vec<_> = self.members.keys().cloned().collect();
        self.members.clear();
        self.owner = None;
        self.device_id = None;
        self.receiving = false;
        self.reset_pool(false, "hardware_failure");
        if let Some(source) = self.source.take() {
            let _ = source.close().await;
        }
        for id in ids {
            if let Ok(session) = self.session(&id) {
                let mut snapshot = session.snapshot();
                self.info(&id, &mut snapshot);
                snapshot.error = Some(error.to_string());
                snapshot.transition(State::Error, "hardware_failure");
                session.publish(snapshot);
            }
        }
    }
    pub(super) async fn close(&mut self, reason: &str) {
        let ids: Vec<_> = self.members.keys().cloned().collect();
        self.members.clear();
        self.owner = None;
        self.device_id = None;
        self.receiving = false;
        self.reset_pool(false, "source_released");
        if let Some(source) = self.source.take()
            && let Err(error) = source.close().await
        {
            tracing::warn!(%error, "USB cleanup failed");
        }
        for id in ids {
            self.publish(&id, State::Disconnected, reason);
        }
    }
}
