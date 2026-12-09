use crate::{
    channel::{Channel, available_range},
    domain::{Capabilities, Error, Rf, Snapshot, State},
    iq_pool::IqPool,
    session::{Session, Sessions},
    source::Source,
};
use std::{collections::BTreeMap, sync::Arc};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Duration, Instant, interval, timeout},
};
#[path = "actor_commands.rs"]
mod commands;
#[path = "actor_recording.rs"]
mod recording;
#[path = "actor_stream.rs"]
mod stream;

pub enum Operation {
    Connect(String),
    Record {
        rf: Rf,
        channel: Channel,
        sink: mpsc::Sender<kanade_recording::CaptureBlock>,
    },
    Configure(Rf),
    Tune(Channel),
    Center,
    Start,
    Stop,
    Disconnect,
    Shutdown,
}
pub struct Command {
    pub id: String,
    pub operation: Operation,
    pub reply: oneshot::Sender<Result<Snapshot, Error>>,
}
struct Member {
    channel: Option<Channel>,
    active: bool,
    order: u64,
    recording: bool,
    suspended: bool,
    capture: Option<mpsc::Sender<kanade_recording::CaptureBlock>>,
}
struct Actor {
    last_samples: Instant,
    owner: Option<String>,
    device_id: Option<String>,
    source: Option<Source>,
    members: BTreeMap<String, Member>,
    next_member: u64,
    rf: Rf,
    previous_rf: Option<Rf>,
    generation: u32,
    generations: Arc<std::sync::atomic::AtomicU32>,
    capabilities: Capabilities,
    tuner: String,
    supports_hf: bool,
    receiving: bool,
    sequence: u64,
    pool: IqPool,
    buffer_event: u64,
    pool_generation: u32,
    sessions: Sessions,
    test_source: bool,
}

pub async fn run(
    mut commands: mpsc::Receiver<Command>,
    sessions: Sessions,
    test_source: bool,
    generations: Arc<std::sync::atomic::AtomicU32>,
) {
    let mut actor = Actor {
        last_samples: Instant::now(),
        owner: None,
        device_id: None,
        source: None,
        members: BTreeMap::new(),
        next_member: 0,
        rf: Rf::default(),
        previous_rf: None,
        generation: 0,
        generations,
        capabilities: Capabilities::default(),
        tuner: String::new(),
        supports_hf: false,
        receiving: false,
        sequence: 0,
        pool: IqPool::new(Rf::default().sample_rate_hz),
        buffer_event: 0,
        pool_generation: 0,
        sessions,
        test_source,
    };
    let mut tick = interval(Duration::from_secs(1));
    loop {
        let deadline = actor.pool.deadline();
        tokio::select! {
            biased;
            command = commands.recv() => {
                let Some(command) = command else { break };
                if matches!(command.operation, Operation::Shutdown) {
                    actor.close("server_shutdown").await;
                    let _ = command.reply.send(Ok(Snapshot::new(String::new())));
                    break;
                }
                let result = actor.command(&command.id, command.operation).await;
                let _ = command.reply.send(result);
            }
            _ = tick.tick() => {
                if actor.receiving && actor.last_samples.elapsed() > Duration::from_secs(3) {
                    actor.fail(Error("USB sample read timed out; reconnect the receiver".into())).await;
                }
                actor.refresh();
            }
            _ = delivery_due(deadline), if actor.receiving => actor.deliver(),
            block = read(&mut actor.source), if actor.receiving => {
                match block {
                    Ok(bytes) => if let Err(error) = actor.capture(bytes) { actor.fail(error).await; },
                    Err(error) => actor.fail(error).await,
                }
            }
        }
    }
    actor.close("service_stopped").await;
}
async fn delivery_due(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}
async fn read(source: &mut Option<Source>) -> Result<Vec<u8>, Error> {
    match source {
        Some(source) => timeout(Duration::from_secs(3), source.read())
            .await
            .map_err(|_| Error("USB sample read timed out; reconnect the receiver".into()))?,
        None => std::future::pending().await,
    }
}
impl Actor {
    fn session(&self, id: &str) -> Result<Arc<Session>, Error> {
        self.sessions
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| Error("Receiver session has ended".into()))
    }
    fn peers(&self, id: &str) -> Vec<Channel> {
        self.members
            .iter()
            .filter(|(other, member)| other.as_str() != id && !member.suspended)
            .filter_map(|(_, member)| {
                member.channel.or_else(|| {
                    member.active.then_some(Channel {
                        frequency_hz: self.rf.center_hz,
                        bandwidth_hz: (self.rf.sample_rate_hz as f64 * 0.88) as u32,
                    })
                })
            })
            .collect()
    }
    fn info(&self, id: &str, snapshot: &mut Snapshot) {
        snapshot.rf = self.rf;
        snapshot.generation = self.generation;
        snapshot.capabilities = self.capabilities.clone();
        snapshot.tuner = self.tuner.clone();
        snapshot.supports_hf = self.supports_hf;
        snapshot.recording_locked = self.locked();
        snapshot.controller = self.owner.as_deref() == Some(id) && !self.locked();
        snapshot.suspension_reason = self.members.get(id).filter(|m|m.suspended).map(|_|"Recording has priority; choose a frequency inside the current capture or wait for recording to finish.".into());
        snapshot.subscriber_count = self
            .members
            .values()
            .filter(|member| !member.recording && (member.active || member.channel.is_some()))
            .count() as u32;
        let bandwidth = self
            .members
            .get(id)
            .and_then(|member| member.channel)
            .map_or(200_000, |channel| channel.bandwidth_hz);
        let minimum = if self.supports_hf {
            100_000
        } else {
            28_800_000
        };
        (snapshot.tuning_min_hz, snapshot.tuning_max_hz) =
            available_range(self.rf.sample_rate_hz, bandwidth, &self.peers(id), minimum);
        if self.locked() {
            let half = self.rf.sample_rate_hz as f64 * 0.44 - bandwidth as f64 / 2.;
            snapshot.tuning_min_hz =
                (self.rf.center_hz as f64 - half).ceil().max(minimum as f64) as u32;
            snapshot.tuning_max_hz = (self.rf.center_hz as f64 + half)
                .floor()
                .min(1_766_000_000.) as u32;
        }
    }
    fn publish(&self, id: &str, state: State, reason: &str) {
        if let Ok(session) = self.session(id) {
            let mut snapshot = session.snapshot();
            self.info(id, &mut snapshot);
            snapshot.error = None;
            snapshot.transition(state, reason);
            session.publish(snapshot);
        }
    }
    fn refresh(&self) {
        for id in self.members.keys() {
            if let Ok(session) = self.session(id) {
                let mut snapshot = session.snapshot();
                self.info(id, &mut snapshot);
                session.publish(snapshot);
            }
        }
    }
    fn bump_generation(&mut self) -> Result<(), Error> {
        use std::sync::atomic::Ordering;
        let previous = self
            .generations
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1).filter(|v| *v <= i32::MAX as u32)
            })
            .map_err(|_| Error("Session generation exhausted".into()))?;
        self.generation = previous + 1;
        Ok(())
    }
}
