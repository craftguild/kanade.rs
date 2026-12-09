use super::{Actor, Member, Operation};
use crate::{
    channel::{Channel, automatic_rate, available_range, select_center},
    domain::{Error, Rf, Snapshot, State},
    source::Source,
};

impl Actor {
    pub(super) async fn command(
        &mut self,
        id: &str,
        operation: Operation,
    ) -> Result<Snapshot, Error> {
        self.session(id)?;
        match operation {
            Operation::Connect(device) => self.connect(id, device).await?,
            Operation::Disconnect => self.disconnect(id).await?,
            Operation::Record { rf, channel, sink } => self.record(id, rf, channel, sink).await?,
            operation => {
                if !self.members.contains_key(id) || self.source.is_none() {
                    return Err(Error("Connect a receiver first".into()));
                }
                match operation {
                    Operation::Tune(channel) => self.tune(id, channel.validate()?).await?,
                    Operation::Center => self.center(id).await?,
                    Operation::Configure(rf) => self.configure(id, rf.validate()?).await?,
                    Operation::Start => self.start(id).await?,
                    Operation::Stop => self.stop(id).await?,
                    _ => unreachable!(),
                }
            }
        }
        Ok(self.session(id)?.snapshot())
    }

    pub(super) async fn connect(&mut self, id: &str, device: String) -> Result<(), Error> {
        if self.members.contains_key(id) {
            return Ok(());
        }
        if self
            .device_id
            .as_ref()
            .is_some_and(|current| current != &device)
        {
            return Err(Error(
                "This source is already serving a different receiver".into(),
            ));
        }
        self.next_member += 1;
        self.members.insert(
            id.into(),
            Member {
                channel: None,
                active: false,
                order: self.next_member,
                recording: false,
                suspended: false,
                capture: None,
            },
        );
        if self.source.is_none() {
            self.owner = Some(id.into());
            self.device_id = Some(device.clone());
            self.publish(id, State::Connecting, "connect_requested");
            let result = async {
                let source = Source::open(&device, self.test_source).await?;
                self.capabilities = source.capabilities();
                self.tuner = source.tuner();
                self.supports_hf = source.supports_hf();
                self.source = Some(source);
                let rate = automatic_rate(self.capabilities.max_sample_rate_hz);
                self.rf = self.source.as_mut().unwrap().configure(Rf { sample_rate_hz: rate, ..Rf::default() }).await?;
                self.rf.validate()?;
                tracing::info!(rate_hz = self.rf.sample_rate_hz, maximum_hz = ?self.capabilities.max_sample_rate_hz, maximum_basis = "driver_contract", "automatic capture rate selected");
                Ok::<_, Error>(())
            }.await;
            if let Err(error) = result {
                self.fail(Error(error.0.clone())).await;
                return Err(error);
            }
        }
        self.publish(id, State::Ready, "usb_connected");
        self.refresh();
        Ok(())
    }

    async fn tune(&mut self, id: &str, channel: Channel) -> Result<(), Error> {
        self.source.as_ref().unwrap().validate(Rf {
            center_hz: channel.frequency_hz,
            ..self.rf
        })?;
        if self.locked() {
            if !channel.fits(self.rf) {
                return Err(Error(
                    "Recording has priority; this frequency is outside the current capture".into(),
                ));
            }
            let member = self.members.get_mut(id).unwrap();
            member.channel = Some(channel);
            member.suspended = false;
            if member.active {
                self.publish(id, State::Receiving, "recording_range_selected");
            }
            self.refresh();
            return Ok(());
        }
        let peers = self.peers(id);
        let minimum = if self.supports_hf {
            100_000
        } else {
            28_800_000
        };
        let center = select_center(self.rf, channel, &peers, minimum).map_err(|_| {
            let (low, high) = available_range(
                self.rf.sample_rate_hz,
                channel.bandwidth_hz,
                &peers,
                minimum,
            );
            Error(format!(
                "Shared capture supports {low}..{high} Hz for this bandwidth"
            ))
        })?;
        if center != self.rf.center_hz {
            self.configure_hardware(Rf {
                center_hz: center,
                ..self.rf
            })
            .await?;
        }
        self.members.get_mut(id).unwrap().channel = Some(channel);
        self.refresh();
        Ok(())
    }

    async fn center(&mut self, id: &str) -> Result<(), Error> {
        if self.locked() {
            self.refresh();
            return Ok(());
        }
        let channel = self.members[id]
            .channel
            .ok_or_else(|| Error("Tune a channel first".into()))?;
        let minimum = if self.supports_hf {
            100_000
        } else {
            28_800_000
        };
        let center = select_center(
            Rf {
                center_hz: channel.frequency_hz,
                ..self.rf
            },
            channel,
            &self.peers(id),
            minimum,
        )?;
        if center != self.rf.center_hz {
            self.configure_hardware(Rf {
                center_hz: center,
                ..self.rf
            })
            .await?;
        }
        self.refresh();
        Ok(())
    }

    async fn configure(&mut self, id: &str, rf: Rf) -> Result<(), Error> {
        if self.locked() {
            return Err(Error("RF settings are locked while recording".into()));
        }
        if self.owner.as_deref() != Some(id) {
            return Err(Error(
                "RF settings are controlled by another session".into(),
            ));
        }
        let rf = Rf {
            sample_rate_hz: automatic_rate(self.capabilities.max_sample_rate_hz),
            ..rf
        };
        self.source.as_ref().unwrap().validate(rf)?;
        let mut channels = self.peers(id);
        if let Some(channel) = self.members[id].channel {
            channels.push(channel);
        }
        if channels.iter().any(|channel| !channel.fits(rf)) {
            return Err(Error(
                "RF settings would move an existing subscriber outside the shared capture".into(),
            ));
        }
        if rf != self.rf {
            self.configure_hardware(rf).await?;
        }
        Ok(())
    }

    pub(super) async fn configure_hardware(&mut self, rf: Rf) -> Result<(), Error> {
        for id in self.members.keys() {
            self.publish(id, State::Configuring, "configuration_requested");
        }
        let resume = self.receiving;
        self.receiving = false;
        let result = async {
            let source = self.source.as_mut().unwrap();
            source.stop().await?;
            self.rf = source.configure(rf).await?;
            self.rf.validate()?;
            self.bump_generation()?;
            if resume {
                self.source.as_mut().unwrap().start().await?;
                self.last_samples = tokio::time::Instant::now();
                self.receiving = true;
            }
            Ok::<_, Error>(())
        }
        .await;
        if let Err(error) = result {
            self.fail(Error(error.0.clone())).await;
            return Err(error);
        }
        self.reset_pool(resume, "rf_generation_reset");
        for (id, member) in &self.members {
            self.publish(
                id,
                if member.suspended {
                    State::Suspended
                } else if member.active {
                    State::Receiving
                } else {
                    State::Ready
                },
                "configuration_applied",
            );
        }
        Ok(())
    }

    pub(super) async fn start(&mut self, id: &str) -> Result<(), Error> {
        if self.members[id].active {
            return Ok(());
        }
        if !self.receiving {
            if let Err(error) = self.source.as_mut().unwrap().start().await {
                self.fail(Error(error.0.clone())).await;
                return Err(error);
            }
            self.bump_generation()?;
            self.last_samples = tokio::time::Instant::now();
            self.receiving = true;
            self.reset_pool(true, "source_started");
        }
        self.members.get_mut(id).unwrap().active = true;
        self.publish(
            id,
            if self.members[id].suspended {
                State::Suspended
            } else {
                State::Receiving
            },
            "reception_started",
        );
        self.refresh();
        Ok(())
    }

    pub(super) async fn stop(&mut self, id: &str) -> Result<(), Error> {
        if !self.members[id].active && self.members[id].channel.is_none() {
            return Ok(());
        }
        if self.members[id].active {
            self.publish(id, State::Stopping, "stop_requested");
        }
        let member = self.members.get_mut(id).unwrap();
        member.active = false;
        member.channel = None;
        member.suspended = false;
        member.capture = None;
        if self.receiving
            && !self
                .members
                .values()
                .any(|member| member.active && !member.suspended)
        {
            self.receiving = false;
            self.reset_pool(false, "source_stopped");
            if let Err(error) = self.source.as_mut().unwrap().stop().await {
                self.fail(Error(error.0.clone())).await;
                return Err(error);
            }
        }
        self.publish(id, State::Ready, "reception_stopped");
        self.refresh();
        Ok(())
    }

    async fn disconnect(&mut self, id: &str) -> Result<(), Error> {
        if self.members.contains_key(id) {
            self.stop(id).await?;
            let recording = self.members.remove(id).is_some_and(|m| m.recording);
            if recording && !self.locked() {
                self.restore_listeners().await?;
            }
        }
        if self.owner.as_deref() == Some(id) {
            let next = self
                .members
                .iter()
                .min_by_key(|(_, member)| member.order)
                .map(|(id, _)| id.clone());
            tracing::info!(previous = id, next = ?next, "receiver controller transferred");
            self.owner = next;
        }
        if self.members.is_empty() {
            self.receiving = false;
            self.reset_pool(false, "source_released");
            if let Some(source) = self.source.take()
                && let Err(error) = source.close().await
            {
                tracing::warn!(%error, "USB cleanup failed");
            }
            self.device_id = None;
        }
        self.publish(id, State::Disconnected, "disconnect_requested");
        self.refresh();
        Ok(())
    }
}
