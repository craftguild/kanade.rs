use crate::{
    domain::{Error, Rf},
    session::Radio,
};
use kanade_recording::{
    RecordRequest, Run, Schedule, ScheduleInput, Store,
    calendar::{self, Reservation},
};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering},
    },
};
use tokio::sync::{Notify, watch};
mod execution;
pub(crate) mod http;
mod scheduler;

#[derive(Clone)]
pub struct Recordings(Arc<Inner>);
struct Inner {
    radio: Radio,
    store: Store,
    active: Mutex<HashMap<String, Active>>,
    plan: RwLock<Arc<Vec<Reservation>>>,
    mutation: tokio::sync::Mutex<()>,
    changes: watch::Sender<i32>,
    stopping: AtomicBool,
    cursor: AtomicI64,
    next_schedule_expiry: AtomicI64,
    finished: Notify,
}
pub struct Status {
    pub revision: i32,
    pub timezone: String,
    pub active_runs: Vec<Run>,
    pub last_failure: Option<Run>,
    pub schedule_warning: Option<String>,
}
struct Active {
    session: String,
    stop: Arc<AtomicU8>,
    run: Run,
}
pub(crate) fn error(e: impl std::fmt::Display) -> Error {
    Error(e.to_string())
}
impl Radio {
    pub async fn enable_recordings(&self, store: Store) -> Result<Recordings, Error> {
        let mut capture_radio = self.clone();
        capture_radio.recordings = Arc::default();
        let (changes, _) = watch::channel(0);
        let service = Recordings(Arc::new(Inner {
            radio: capture_radio,
            store,
            active: Mutex::default(),
            plan: RwLock::new(Arc::new(Vec::new())),
            mutation: tokio::sync::Mutex::new(()),
            changes,
            stopping: AtomicBool::new(false),
            cursor: AtomicI64::new(kanade_recording::now()),
            next_schedule_expiry: AtomicI64::new(i64::MAX),
            finished: Notify::new(),
        }));
        self.recordings
            .set(service.clone())
            .map_err(|_| Error("Recording service is already running".into()))?;
        service.revalidate().await?;
        let task = service.clone();
        tokio::spawn(async move {
            task.scheduler().await;
        });
        Ok(service)
    }
    pub(crate) fn recorder(&self) -> Result<&Recordings, Error> {
        self.recordings
            .get()
            .ok_or_else(|| Error("Recording service is unavailable".into()))
    }
}
impl Recordings {
    pub fn store(&self) -> &Store {
        &self.0.store
    }
    pub fn subscribe(&self) -> watch::Receiver<i32> {
        self.0.changes.subscribe()
    }
    pub fn next_start_at(&self, schedule: &str) -> Option<i64> {
        let after = kanade_recording::now().max(self.0.cursor.load(Ordering::Acquire));
        self.0
            .plan
            .read()
            .unwrap()
            .iter()
            .filter(|r| r.schedule == schedule && r.start > after)
            .map(|r| r.start)
            .min()
    }
    fn changed(&self) {
        self.0
            .changes
            .send_modify(|r| *r = r.wrapping_add(1).max(1));
    }
    pub async fn status(&self) -> Result<Status, Error> {
        let revision = *self.0.changes.borrow();
        Ok(Status {
            revision,
            timezone: self.store().timezone().into(),
            active_runs: self.store().active_runs().await.map_err(error)?,
            last_failure: self.store().last_failure().await.map_err(error)?,
            schedule_warning: self.store().schedule_warning().await.map_err(error)?,
        })
    }
    pub async fn save_schedule(
        &self,
        key: Option<&str>,
        mut input: ScheduleInput,
    ) -> Result<Schedule, Error> {
        let _guard = self.0.mutation.lock().await;
        if let Some(key) = key {
            let old = self.store().schedule(key).await.map_err(error)?;
            input.validate_calendar_update(&old.input).map_err(error)?;
            let mut intended = input.clone();
            intended.revision = Some(old.revision);
            if old.status == "enabled"
                && serde_json::to_value(&old.input).map_err(error)?
                    == serde_json::to_value(&intended).map_err(error)?
            {
                return Ok(old);
            }
            if input.revision != Some(old.revision) {
                return Err(Error("Schedule changed; reload before editing".into()));
            }
        }
        if key.is_none() {
            self.validate_device(&mut input.request, true).await?;
        }
        let mut event = calendar::event(&input, self.store().timezone()).map_err(error)?;
        if let Some(key) = key {
            event["uid"] = self.store().schedule(key).await.map_err(error)?.event["uid"].clone();
        }
        let now = kanade_recording::now();
        if key.is_none()
            && input.calendar.frequency == "once"
            && calendar::start_time(&input.calendar.start, self.store().timezone())
                .map_err(error)?
                <= now
        {
            return Err(Error(
                "Choose a future start time for a one-time schedule".into(),
            ));
        }
        let until = calendar::horizon(now);
        let mut values = self.plan_without(key).await?;
        values.extend(self.reservations(key.unwrap_or("new"), &input, &event, now, until)?);
        calendar::validate_reservations(&values, |_| {
            crate::channel::automatic_rate(crate::source::backend_capabilities().max_sample_rate_hz)
        })
        .map_err(error)?;
        self.validate_active(&values)?;
        let schedule = self
            .store()
            .save_schedule(key, input, event, until)
            .await
            .map_err(error)?;
        self.revalidate().await?;
        self.changed();
        Ok(schedule)
    }
    pub async fn delete_schedule(&self, key: &str) -> Result<bool, Error> {
        let _guard = self.0.mutation.lock().await;
        self.store()
            .schedule_status(
                key,
                "deleted",
                calendar::horizon(kanade_recording::now()),
                None,
            )
            .await
            .map_err(error)?;
        self.revalidate().await?;
        self.changed();
        Ok(true)
    }
    pub async fn delete_file(&self, key: &str) -> Result<bool, Error> {
        let result = self.store().delete_output(key).await;
        self.changed();
        result.map_err(error)?;
        Ok(true)
    }
    async fn validate_device(
        &self,
        request: &mut RecordRequest,
        schedule: bool,
    ) -> Result<(), Error> {
        request.validate().map_err(error)?;
        let devices = self.0.radio.devices.borrow().clone();
        let matching: Vec<_> = devices
            .iter()
            .filter(|d| d.id == request.device_id)
            .collect();
        if matching.len() != 1 {
            return Err(Error(
                "Receiver is unavailable or its identity is ambiguous".into(),
            ));
        }
        request.device_name = matching[0].name.clone();
        if schedule
            && ((!request.device_id.starts_with("serial:") || matching[0].serial.is_empty())
                && !request.device_id.starts_with("test-"))
        {
            return Err(Error(
                "Scheduled recording requires a receiver with a unique stable serial number".into(),
            ));
        }
        let session = self.0.radio.recording_session();
        let result = self
            .0
            .radio
            .execute(
                session.clone(),
                crate::actor::Operation::Connect(request.device_id.clone()),
            )
            .await;
        self.0.radio.release(session).await;
        let snapshot = result?;
        if request.tuning.frequency < 28_800_000 && !snapshot.supports_hf {
            return Err(Error(
                "HF reception is not supported by this receiver".into(),
            ));
        }
        Ok(())
    }
    pub async fn shutdown(&self) {
        self.0.stopping.store(true, Ordering::Release);
        let _guard = self.0.mutation.lock().await;
        let ids: Vec<_> = self.0.active.lock().unwrap().keys().cloned().collect();
        for key in ids {
            let _ = self
                .stop_with_reason(&key, kanade_recording::capture::STOP_SHUTDOWN)
                .await;
        }
        loop {
            let notified = self.0.finished.notified();
            if self.0.active.lock().unwrap().is_empty() {
                break;
            }
            tokio::select! {_=notified=>{},_=tokio::time::sleep(std::time::Duration::from_millis(50))=>{}}
        }
    }
}
