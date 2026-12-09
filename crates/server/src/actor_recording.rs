use super::Actor;
use crate::{
    channel::{Channel, select_center},
    domain::{Error, Rf, State},
};
use kanade_recording::CaptureBlock;
use tokio::sync::mpsc;
impl Actor {
    pub(super) fn locked(&self) -> bool {
        self.members.values().any(|m| m.recording)
    }
    pub(super) async fn record(
        &mut self,
        id: &str,
        mut rf: Rf,
        channel: Channel,
        sink: mpsc::Sender<CaptureBlock>,
    ) -> Result<(), Error> {
        channel.validate()?;
        rf.sample_rate_hz = self.rf.sample_rate_hz;
        self.source.as_ref().unwrap().validate(rf)?;
        if self.locked() {
            if rf.gain_db != self.rf.gain_db || rf.ppm != self.rf.ppm || !channel.fits(self.rf) {
                return Err(Error(
                    "Recording conflicts with the active RF reservation".into(),
                ));
            }
        } else {
            self.previous_rf = Some(self.rf);
            for m in self.members.values_mut().filter(|m| !m.recording) {
                m.suspended = m.channel.is_some_and(|c| !c.fits(rf));
            }
            if rf != self.rf {
                self.configure_hardware(rf).await?;
            }
        }
        let member = self.members.get_mut(id).unwrap();
        member.channel = Some(channel);
        member.recording = true;
        member.capture = Some(sink);
        member.suspended = false;
        self.start(id).await?;
        for (key, m) in &self.members {
            if m.suspended {
                self.publish(key, State::Suspended, "recording_priority");
            }
        }
        self.refresh();
        Ok(())
    }
    pub(super) async fn restore_listeners(&mut self) -> Result<(), Error> {
        let Some(mut rf) = self.previous_rf.take() else {
            return Ok(());
        };
        let minimum = if self.supports_hf {
            100_000
        } else {
            28_800_000
        };
        let mut channels = Vec::new();
        let mut members: Vec<_> = self
            .members
            .iter()
            .filter(|(_, m)| !m.recording)
            .map(|(id, m)| (id.clone(), m.order))
            .collect();
        members.sort_by_key(|(_, order)| *order);
        for (id, _) in &members {
            if let Some(channel) = self.members[id].channel {
                if let Ok(center) = select_center(rf, channel, &channels, minimum) {
                    rf.center_hz = center;
                    channels.push(channel);
                    self.members.get_mut(id).unwrap().suspended = false;
                } else {
                    self.members.get_mut(id).unwrap().suspended = true;
                }
            }
        }
        if self.source.is_some() && rf != self.rf {
            self.configure_hardware(rf).await?;
        }
        if !self.receiving && self.members.values().any(|m| m.active && !m.suspended) {
            self.source.as_mut().unwrap().start().await?;
            self.bump_generation()?;
            self.receiving = true;
            self.last_samples = tokio::time::Instant::now();
            self.reset_pool(true, "recording_finished");
        }
        for (id, _) in members {
            let m = &self.members[&id];
            self.publish(
                &id,
                if m.suspended {
                    State::Suspended
                } else if m.active {
                    State::Receiving
                } else {
                    State::Ready
                },
                "recording_finished",
            );
        }
        self.refresh();
        Ok(())
    }
}
