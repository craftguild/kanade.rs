use crate::{
    actor::{Command, Operation},
    domain::{Device, Error, Snapshot, State},
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};
use tokio::sync::{broadcast, mpsc, oneshot, watch};

pub struct Session {
    pub status: watch::Sender<Snapshot>,
    pub iq: broadcast::Sender<Arc<Vec<u8>>>,
    pub device: Mutex<Option<String>>,
    pub internal: bool,
    pub received: AtomicU64,
    pub dropped: AtomicU64,
}

impl Session {
    fn new(id: String, internal: bool) -> Self {
        let (status, _) = watch::channel(Snapshot::new(id));
        let (iq, _) = broadcast::channel(4);
        Self {
            status,
            iq,
            device: Mutex::new(None),
            internal,
            received: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.status.borrow().clone();
        snapshot.received_bytes = self.received.load(Ordering::Relaxed);
        snapshot.dropped_blocks = self.dropped.load(Ordering::Relaxed);
        snapshot
    }
    pub fn publish(&self, mut snapshot: Snapshot) {
        snapshot.revision = self.status.borrow().revision.saturating_add(1);
        self.status.send_replace(snapshot);
    }
}

pub type Sessions = Arc<Mutex<HashMap<String, Arc<Session>>>>;

#[derive(Clone)]
pub struct Radio {
    pub(crate) sessions: Sessions,
    actors: Arc<Mutex<HashMap<String, mpsc::Sender<Command>>>>,
    generations: Arc<AtomicU32>,
    pub(crate) recordings: Arc<std::sync::OnceLock<crate::recordings::Recordings>>,
    pub(crate) test_source: bool,
    pub(crate) shutdown: watch::Sender<bool>,
    pub(crate) devices: watch::Sender<Vec<Device>>,
}

impl Radio {
    pub fn new(test_source: bool) -> Self {
        let sessions = Sessions::default();
        let (shutdown, _) = watch::channel(false);
        let devices = crate::inventory::start(test_source, shutdown.subscribe());
        Self {
            sessions,
            actors: Arc::default(),
            generations: Arc::default(),
            recordings: Arc::default(),
            test_source,
            shutdown,
            devices,
        }
    }
    #[cfg(feature = "test-source")]
    pub fn set_test_devices(&self, devices: Vec<Device>) {
        assert!(
            self.test_source,
            "Fixture inventory cannot control physical devices"
        );
        self.devices.send_replace(devices);
    }
    pub fn create_session(&self) -> Result<(String, Arc<Session>), Error> {
        let mut sessions = self.sessions.lock().unwrap();
        if sessions.values().filter(|s| !s.internal).count() >= 8 {
            return Err(Error("Too many browser sessions".into()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let session = Arc::new(Session::new(id.clone(), false));
        sessions.insert(id.clone(), session.clone());
        Ok((id, session))
    }
    pub fn session(&self, id: &str) -> Result<Arc<Session>, Error> {
        self.sessions
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| Error("Receiver session has ended".into()))
    }
    pub async fn execute(&self, id: String, operation: Operation) -> Result<Snapshot, Error> {
        let session = self.session(&id)?;
        let device = match &operation {
            Operation::Connect(device) => device.clone(),
            _ => match session.device.lock().unwrap().clone() {
                Some(device) => device,
                None if matches!(operation, Operation::Disconnect) => return Ok(session.snapshot()),
                None => return Err(Error("Connect a receiver first".into())),
            },
        };
        if matches!(operation, Operation::Connect(_)) {
            let mut selected = session.device.lock().unwrap();
            if selected.as_ref().is_some_and(|value| value != &device)
                && !matches!(session.snapshot().state, State::Error | State::Disconnected)
            {
                return Err(Error("Disconnect before selecting another receiver".into()));
            }
            if selected.as_ref() != Some(&device) {
                let mut snapshot = session.snapshot();
                snapshot.transition(State::Connecting, "connect_requested");
                session.publish(snapshot);
            }
            *selected = Some(device.clone());
        }
        let commands = {
            let mut actors = self.actors.lock().unwrap();
            actors
                .entry(device)
                .or_insert_with(|| {
                    let (commands, receive) = mpsc::channel(32);
                    tokio::spawn(crate::actor::run(
                        receive,
                        self.sessions.clone(),
                        self.test_source,
                        self.generations.clone(),
                    ));
                    commands
                })
                .clone()
        };
        let (reply, result) = oneshot::channel();
        commands
            .send(Command {
                id,
                operation,
                reply,
            })
            .await
            .map_err(|_| Error("Receiver service stopped".into()))?;
        result
            .await
            .map_err(|_| Error("Receiver service stopped".into()))?
    }
    pub async fn release(&self, id: String) {
        let _ = self.execute(id.clone(), Operation::Disconnect).await;
        self.sessions.lock().unwrap().remove(&id);
    }
    pub async fn shutdown(&self) {
        self.shutdown.send_replace(true);
        if let Some(recordings) = self.recordings.get() {
            recordings.shutdown().await;
        }
        let commands: Vec<_> = self.actors.lock().unwrap().values().cloned().collect();
        for commands in commands {
            let (reply, result) = oneshot::channel();
            let _ = commands
                .send(Command {
                    id: String::new(),
                    operation: Operation::Shutdown,
                    reply,
                })
                .await;
            let _ = result.await;
        }
    }
    pub(crate) fn recording_session(&self) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.sessions
            .lock()
            .unwrap()
            .insert(id.clone(), Arc::new(Session::new(id.clone(), true)));
        id
    }
}
