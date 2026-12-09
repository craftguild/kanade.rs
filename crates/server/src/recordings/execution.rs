use super::scheduler::channel;
use super::*;
use crate::actor::Operation;
use kanade_recording::capture::{STOP_NORMAL, STOP_SHUTDOWN};
impl Recordings {
    pub async fn start(
        &self,
        mut request: RecordRequest,
        request_id: String,
    ) -> Result<Run, Error> {
        let _guard = self.0.mutation.lock().await;
        if uuid::Uuid::parse_str(&request_id).is_err() {
            return Err(Error("A recording request requires a UUID".into()));
        }
        self.validate_device(&mut request, false).await?;
        self.revalidate().await?;
        self.launch(request, format!("manual:{request_id}"), None, None)
            .await
    }
    fn recording_rf(
        &self,
        request: &RecordRequest,
        reservation: Option<&Reservation>,
    ) -> Result<Rf, Error> {
        let active = self
            .0
            .active
            .lock()
            .unwrap()
            .values()
            .find(|a| a.run.request.device_id == request.device_id)
            .map(|a| a.session.clone());
        if let Some(session) = active {
            return Ok(self.0.radio.session(&session)?.snapshot().rf);
        }
        let mut center = request.tuning.frequency;
        if let Some(r) = reservation {
            let plan = self.0.plan.read().unwrap().clone();
            let group = calendar::component(&plan, &request.device_id, r.start, r.end);
            let mut low = request.edges().0;
            let mut high = request.edges().1;
            for r in group {
                low = low.min(r.request.edges().0);
                high = high.max(r.request.edges().1);
            }
            center = ((low + high) / 2.).round() as u32;
        }
        Ok(Rf {
            center_hz: center,
            sample_rate_hz: crate::channel::automatic_rate(
                crate::source::backend_capabilities().max_sample_rate_hz,
            ),
            gain_db: request.source.gain_db,
            ppm: request.source.ppm,
        })
    }
    fn manual_deadline(&self, request: &RecordRequest, rf: Rf) -> Option<i64> {
        let plan = self.0.plan.read().unwrap().clone();
        let now = kanade_recording::now();
        let mut deadline = None;
        for r in plan
            .iter()
            .filter(|r| r.request.device_id == request.device_id && r.end > now)
        {
            let group = calendar::component(&plan, &request.device_id, r.start, r.end);
            if group
                .iter()
                .any(|p| !channel(&p.request).fits(rf) || p.request.source != request.source)
            {
                deadline = Some(deadline.map_or(r.start, |d: i64| d.min(r.start)));
            }
        }
        deadline
    }
    pub(super) async fn launch(
        &self,
        request: RecordRequest,
        request_id: String,
        reservation: Option<&Reservation>,
        planned_end: Option<i64>,
    ) -> Result<Run, Error> {
        if self.0.stopping.load(Ordering::Acquire) {
            return Err(Error("Recording server is stopping".into()));
        }
        // A scheduled job may preempt an indefinite manual job created before this reservation existed.
        if let Some(r) = reservation {
            let peers: Vec<_> = self
                .0
                .active
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, a)| {
                    a.run.schedule_id.is_none() && a.run.request.device_id == request.device_id
                })
                .map(|(id, a)| (id.clone(), a.session.clone(), a.run.request.source.clone()))
                .collect();
            let plan = self.0.plan.read().unwrap().clone();
            let group = calendar::component(&plan, &request.device_id, r.start, r.end);
            for (key, session, hardware) in peers {
                let rf = self.0.radio.session(&session)?.snapshot().rf;
                if group
                    .iter()
                    .any(|r| !channel(&r.request).fits(rf) || r.request.source != hardware)
                {
                    self.stop(&key).await?;
                }
            }
        }
        let (mut run, fresh) = self
            .store()
            .create_run(
                &request_id,
                &request,
                reservation.map(|r| (r.schedule.as_str(), r.name.as_str())),
                planned_end,
            )
            .await
            .map_err(error)?;
        if !fresh {
            return Ok(run);
        }
        let session = self.0.radio.recording_session();
        let setup = async {
            if self
                .0
                .radio
                .devices
                .borrow()
                .iter()
                .filter(|d| d.id == request.device_id)
                .count()
                != 1
            {
                return Err(Error(
                    "Receiver is unavailable or its identity is ambiguous".into(),
                ));
            }
            let connected = self
                .0
                .radio
                .execute(
                    session.clone(),
                    Operation::Connect(request.device_id.clone()),
                )
                .await?;
            let mut rf = self.recording_rf(&request, reservation)?;
            let group = reservation
                .map(|r| {
                    calendar::component(
                        &self.0.plan.read().unwrap(),
                        &request.device_id,
                        r.start,
                        r.end,
                    )
                })
                .unwrap_or_default();
            if channel(&request).fits(connected.rf)
                && group.iter().all(|r| channel(&r.request).fits(connected.rf))
            {
                rf.center_hz = connected.rf.center_hz;
            }
            rf.gain_db = request.source.gain_db;
            rf.ppm = request.source.ppm;
            let (sink, input) = tokio::sync::mpsc::channel(16);
            let captured = self
                .0
                .radio
                .execute(
                    session.clone(),
                    Operation::Record {
                        rf,
                        channel: channel(&request),
                        sink,
                    },
                )
                .await?;
            if group.iter().any(|r| !channel(&r.request).fits(captured.rf)) {
                return Err(Error(
                    "Receiver could not cover all reserved channels at its actual RF configuration"
                        .into(),
                ));
            }
            Ok::<_, Error>((input, captured.rf))
        }
        .await;
        let (input, actual_rf) = match setup {
            Ok(input) => input,
            Err(e) => {
                self.0.radio.release(session).await;
                self.store()
                    .run_state(&run.id, "failed", Some(e.to_string()))
                    .await
                    .map_err(error)?;
                self.changed();
                return Err(e);
            }
        };
        if reservation.is_none() {
            run.planned_end = self.manual_deadline(&request, actual_rf);
            self.store()
                .run_deadline(&run.id, run.planned_end)
                .await
                .map_err(error)?;
        }
        let stop = Arc::new(AtomicU8::new(0));
        self.0.active.lock().unwrap().insert(
            run.id.clone(),
            Active {
                session: session.clone(),
                stop: stop.clone(),
                run: run.clone(),
            },
        );
        let service = self.clone();
        let job = run.clone();
        let handle = tokio::runtime::Handle::current();
        tokio::spawn(async move {
            let store = service.store().clone();
            let recording = job.clone();
            let flag = stop.clone();
            let result = tokio::task::spawn_blocking(move || {
                kanade_recording::capture::record(store, recording, input, flag, handle)
            })
            .await;
            service.0.radio.release(session).await;
            let cancelled = matches!(
                &result,
                Ok(Ok(kanade_recording::capture::Outcome::Cancelled))
            );
            let failure = match result {
                Ok(Ok(_)) => None,
                Ok(Err(e)) => Some(e.to_string()),
                Err(e) => Some(format!("Recording worker stopped: {e}")),
            };
            let state = if stop.load(Ordering::Acquire) == STOP_SHUTDOWN {
                "interrupted"
            } else if cancelled {
                "cancelled"
            } else if failure.is_some() {
                "failed"
            } else {
                "completed"
            };
            if let Err(e) = service.store().run_state(&job.id, state, failure).await {
                tracing::error!(run=%job.id,error=%e,"recording finalization failed");
            }
            if (state == "failed" || state == "interrupted")
                && let Err(e) = service.store().incomplete_outputs(&job.id).await
            {
                tracing::error!(run=%job.id,error=%e,"incomplete recording cleanup failed");
            }
            service.0.active.lock().unwrap().remove(&job.id);
            service.changed();
            service.0.finished.notify_waiters();
        });
        self.changed();
        Ok(run)
    }
    pub(super) async fn refresh_manual_deadlines(&self) -> Result<(), Error> {
        let active: Vec<_> = self
            .0
            .active
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, a)| a.run.schedule_id.is_none())
            .map(|(id, a)| (id.clone(), a.session.clone(), a.run.clone()))
            .collect();
        for (id, session, run) in active {
            let Ok(session) = self.0.radio.session(&session) else {
                continue;
            };
            let end = self.manual_deadline(&run.request, session.snapshot().rf);
            if run.planned_end != end {
                self.store().run_deadline(&id, end).await.map_err(error)?;
                if let Some(active) = self.0.active.lock().unwrap().get_mut(&id) {
                    active.run.planned_end = end;
                }
            }
        }
        Ok(())
    }
    pub async fn stop(&self, key: &str) -> Result<bool, Error> {
        self.stop_with_reason(key, STOP_NORMAL).await
    }
    pub(super) async fn stop_with_reason(&self, key: &str, reason: u8) -> Result<bool, Error> {
        let active = self
            .0
            .active
            .lock()
            .unwrap()
            .get(key)
            .map(|a| (a.session.clone(), a.stop.clone()));
        if let Some((session, stop)) = active {
            stop.compare_exchange(0, reason, Ordering::AcqRel, Ordering::Acquire)
                .ok();
            self.0.radio.release(session).await;
            loop {
                let notified = self.0.finished.notified();
                if !self.0.active.lock().unwrap().contains_key(key) {
                    break;
                }
                tokio::select! {_=notified=>{},_=tokio::time::sleep(std::time::Duration::from_millis(20))=>{}}
            }
        } else {
            self.store().run(key).await.map_err(error)?;
        }
        Ok(true)
    }
}
