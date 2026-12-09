use super::*;
use crate::channel::Channel;
impl Recordings {
    pub(super) fn reservations(
        &self,
        key: &str,
        input: &ScheduleInput,
        event: &serde_json::Value,
        from: i64,
        to: i64,
    ) -> Result<Vec<Reservation>, Error> {
        calendar::occurrences(event, &input.calendar, self.store().timezone(), from, to)
            .map_err(error)
            .map(|values| {
                values
                    .into_iter()
                    .filter(|(s, _)| *s > from)
                    .map(|(start, end)| Reservation {
                        schedule: key.into(),
                        name: input.name.clone(),
                        start,
                        end,
                        request: input.request.clone(),
                    })
                    .collect()
            })
    }
    pub(super) async fn plan_without(&self, skip: Option<&str>) -> Result<Vec<Reservation>, Error> {
        let now = kanade_recording::now();
        let until = calendar::horizon(now);
        let from = self.0.cursor.load(Ordering::Acquire).min(now);
        let mut values = Vec::new();
        for schedule in self.store().enabled_schedules().await.map_err(error)? {
            if skip != Some(schedule.id.as_str()) {
                values.extend(self.reservations(
                    &schedule.id,
                    &schedule.input,
                    &schedule.event,
                    from,
                    until,
                )?);
            }
        }
        for run in self
            .store()
            .active_runs()
            .await
            .map_err(error)?
            .into_iter()
            .filter(|r| r.schedule_id.is_some())
        {
            values.push(Reservation {
                schedule: format!("active:{}", run.id),
                name: run.schedule_name.unwrap_or_default(),
                start: run.started_at.unwrap_or(now - 1),
                end: run.planned_end.unwrap_or(until),
                request: run.request,
            });
        }
        Ok(values)
    }
    pub(super) async fn revalidate(&self) -> Result<(), Error> {
        let now = kanade_recording::now();
        let until = calendar::horizon(now);
        let from = self.0.cursor.load(Ordering::Acquire).min(now);
        let mut values = Vec::new();
        for run in self
            .store()
            .active_runs()
            .await
            .map_err(error)?
            .into_iter()
            .filter(|r| r.schedule_id.is_some())
        {
            values.push(Reservation {
                schedule: format!("active:{}", run.id),
                name: run.schedule_name.unwrap_or_default(),
                start: run.started_at.unwrap_or(now - 1),
                end: run.planned_end.unwrap_or(until),
                request: run.request,
            });
        }
        for schedule in self.store().enabled_schedules().await.map_err(error)? {
            let candidate =
                self.reservations(&schedule.id, &schedule.input, &schedule.event, from, until);
            let mut tentative = values.clone();
            let result = candidate.and_then(|candidate| {
                tentative.extend(candidate);
                calendar::validate_reservations(&tentative, |_| {
                    crate::channel::automatic_rate(
                        crate::source::backend_capabilities().max_sample_rate_hz,
                    )
                })
                .map_err(error)
            });
            match result {
                Ok(()) => {
                    values = tentative;
                    self.store()
                        .schedule_status(&schedule.id, "enabled", until, None)
                        .await
                        .map_err(error)?;
                }
                Err(e) => {
                    self.store()
                        .schedule_status(
                            &schedule.id,
                            "needs_attention",
                            until,
                            Some(e.to_string()),
                        )
                        .await
                        .map_err(error)?;
                    tracing::warn!(schedule=%schedule.id,error=%e,"schedule requires attention");
                }
            }
        }
        values.sort_by_key(|v| v.start);
        *self.0.plan.write().unwrap() = Arc::new(values);
        self.refresh_schedule_expiry(now).await?;
        self.refresh_manual_deadlines().await?;
        self.changed();
        Ok(())
    }
    async fn refresh_schedule_expiry(&self, now: i64) -> Result<(), Error> {
        let next = self
            .store()
            .next_schedule_expiry(now)
            .await
            .map_err(error)?;
        self.0
            .next_schedule_expiry
            .store(next.unwrap_or(i64::MAX), Ordering::Release);
        Ok(())
    }
    pub(super) fn validate_active(&self, values: &[Reservation]) -> Result<(), Error> {
        for active in self
            .0
            .active
            .lock()
            .unwrap()
            .values()
            .filter(|a| a.run.schedule_id.is_some())
        {
            let snapshot = self.0.radio.session(&active.session)?.snapshot();
            let start = active.run.started_at.unwrap_or_else(kanade_recording::now);
            let group = calendar::component(
                values,
                &active.run.request.device_id,
                start,
                active.run.planned_end.unwrap_or(i64::MAX),
            );
            if group.iter().any(|r| {
                !channel(&r.request).fits(snapshot.rf)
                    || r.request.source != active.run.request.source
            }) {
                return Err(Error(
                    "This schedule would require changing RF settings during an active recording"
                        .into(),
                ));
            }
        }
        Ok(())
    }
    pub(super) async fn scheduler(&self) {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
        let mut shutdown = self.0.radio.shutdown.subscribe();
        let mut previous = self.0.cursor.load(Ordering::Acquire);
        let mut checked = previous;
        let mut notified = previous;
        loop {
            tokio::select! {_=tick.tick()=>{},_=shutdown.changed()=>break,}
            if self.0.stopping.load(Ordering::Acquire) {
                break;
            }
            let _guard = self.0.mutation.lock().await;
            let now = kanade_recording::now();
            if now >= self.0.next_schedule_expiry.load(Ordering::Acquire) {
                match self.refresh_schedule_expiry(now).await {
                    Ok(()) => self.changed(),
                    Err(e) => {
                        tracing::error!(error=%e,"schedule expiration refresh failed");
                        self.0
                            .next_schedule_expiry
                            .store(now.saturating_add(1000), Ordering::Release);
                    }
                }
            }
            let plan = self.0.plan.read().unwrap().clone();
            let ended: Vec<_> = self
                .0
                .active
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, a)| a.run.planned_end.is_some_and(|end| end <= now))
                .map(|(id, _)| id.clone())
                .collect();
            for key in ended {
                let _ = self.stop(&key).await;
            }
            let mut schedule_advanced = false;
            for reservation in plan.iter().filter(|r| {
                r.start > previous && r.start <= now && !r.schedule.starts_with("active:")
            }) {
                schedule_advanced = true;
                if reservation.end <= now {
                    continue;
                }
                let current = self
                    .0
                    .plan
                    .read()
                    .unwrap()
                    .iter()
                    .find(|r| r.schedule == reservation.schedule && r.start == reservation.start)
                    .cloned();
                let Some(reservation) = current else {
                    continue;
                };
                if let Err(e) = self
                    .launch(
                        reservation.request.clone(),
                        format!("schedule:{}:{}", reservation.schedule, reservation.start),
                        Some(&reservation),
                        Some(reservation.end),
                    )
                    .await
                {
                    tracing::error!(schedule=%reservation.schedule,error=%e,"scheduled recording failed");
                }
            }
            if schedule_advanced {
                self.changed();
            }
            if now - checked >= 86_400_000 {
                if let Err(e) = self.revalidate().await {
                    tracing::error!(error=%e,"schedule revalidation failed");
                }
                checked = now;
            }
            previous = previous.max(now);
            self.0.cursor.store(previous, Ordering::Release);
            if now - notified >= 1000 && !self.0.active.lock().unwrap().is_empty() {
                self.changed();
                notified = now;
            }
        }
    }
}
pub(super) fn channel(request: &RecordRequest) -> Channel {
    Channel {
        frequency_hz: request.tuning.frequency,
        bandwidth_hz: request.tuning.bandwidth,
    }
}
