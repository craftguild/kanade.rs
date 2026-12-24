use super::{Store, decode, history::append, json};
use crate::{
    Error, Page, Result, Schedule, ScheduleInput, calendar,
    entities::{run, schedule},
    id, now,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter,
    QueryOrder, Set, TransactionTrait,
};
use std::collections::HashSet;
impl Store {
    pub async fn save_schedule(
        &self,
        key: Option<&str>,
        input: ScheduleInput,
        event: serde_json::Value,
        checked: i64,
    ) -> Result<Schedule> {
        let tx = self.0.db.begin().await?;
        if key.is_none()
            && let Some(request_id) = &input.request_id
            && let Some(old) = schedule::Entity::find_by_id(request_id).one(&tx).await?
        {
            let mut previous: ScheduleInput = decode(old.input.clone())?;
            previous.revision = None;
            let mut incoming = input.clone();
            incoming.revision = None;
            if json(&previous)? != json(&incoming)? {
                return Err(Error(
                    "A schedule request ID cannot be reused with different settings".into(),
                ));
            }
            tx.rollback().await?;
            return self.schedule(&old.id).await;
        }
        let existing = match key {
            Some(key) => Some(
                schedule::Entity::find_by_id(key)
                    .one(&tx)
                    .await?
                    .filter(|v| v.status != "deleted")
                    .ok_or_else(|| Error("Schedule not found".into()))?,
            ),
            None => None,
        };
        if let Some(old) = &existing {
            let previous: ScheduleInput = decode(old.input.clone())?;
            input.validate_calendar_update(&previous)?;
            if input.revision != Some(old.revision) {
                return Err(Error("Schedule changed; reload before editing".into()));
            }
            if json(&previous)? == json(&input)? && old.event == event && old.status == "enabled" {
                tx.rollback().await?;
                return self.schedule(&old.id).await;
            }
        }
        let key = existing.as_ref().map_or_else(
            || input.request_id.clone().unwrap_or_else(id),
            |v| v.id.clone(),
        );
        let previous = existing.as_ref().map(|v| v.status.clone());
        let revision = existing.as_ref().map_or(1, |v| v.revision + 1);
        let created = existing.as_ref().map_or_else(now, |v| v.created_at);
        let mut input = input;
        input.revision = Some(revision);
        input.request_id = Some(key.clone());
        let model = schedule::ActiveModel {
            id: Set(key.clone()),
            name: Set(input.name.clone()),
            device_id: Set(input.request.device_id.clone()),
            input: Set(json(&input)?),
            event: Set(event),
            status: Set("enabled".into()),
            revision: Set(revision),
            created_at: Set(created),
            checked_until: Set(checked),
            error: Set(None),
        };
        if existing.is_some() {
            model.update(&tx).await?;
        } else {
            model.insert(&tx).await?;
        }
        append(
            &tx,
            "schedule",
            &key,
            previous.as_deref(),
            "enabled",
            if existing.is_some() {
                "schedule_edited"
            } else {
                "schedule_created"
            },
        )
        .await?;
        tx.commit().await?;
        self.schedule(&key).await
    }
    pub async fn schedule(&self, key: &str) -> Result<Schedule> {
        let model = schedule::Entity::find_by_id(key)
            .one(&self.0.db)
            .await?
            .ok_or_else(|| Error("Schedule not found".into()))?;
        self.schedule_value(model).await
    }
    pub async fn schedules(&self, page: u64) -> Result<Page<Schedule>> {
        self.schedules_at(page, now()).await
    }
    pub(super) async fn schedules_at(&self, page: u64, at: i64) -> Result<Page<Schedule>> {
        let active: HashSet<_> = run::Entity::find()
            .filter(run::Column::State.is_in(["preparing", "recording", "finalizing"]))
            .all(&self.0.db)
            .await?
            .into_iter()
            .filter_map(|run| run.schedule_id)
            .collect();
        let models = schedule::Entity::find()
            .filter(schedule::Column::Status.ne("deleted"))
            .order_by_desc(schedule::Column::CreatedAt)
            .order_by_desc(schedule::Column::Id)
            .all(&self.0.db)
            .await?;
        let mut visible = Vec::new();
        for model in models {
            let input: ScheduleInput = decode(model.input.clone())?;
            if active.contains(&model.id)
                || calendar::expiration(&input.calendar, self.timezone())?
                    .is_none_or(|end| end > at)
            {
                visible.push(model);
            }
        }
        let total = visible.len() as u64;
        let page = page.min(total.saturating_sub(1) / 50);
        let mut items = Vec::new();
        for model in visible.into_iter().skip((page * 50) as usize).take(50) {
            items.push(self.schedule_value(model).await?);
        }
        Ok(Page { items, total, page })
    }
    pub async fn next_schedule_expiry(&self, after: i64) -> Result<Option<i64>> {
        let models = schedule::Entity::find()
            .filter(schedule::Column::Status.ne("deleted"))
            .all(&self.0.db)
            .await?;
        let mut next = None;
        for model in models {
            let input: ScheduleInput = decode(model.input)?;
            if let Some(end) = calendar::expiration(&input.calendar, self.timezone())?
                && end > after
            {
                next = Some(next.map_or(end, |old: i64| old.min(end)));
            }
        }
        Ok(next)
    }
    pub async fn enabled_schedules(&self) -> Result<Vec<Schedule>> {
        let models = schedule::Entity::find()
            .filter(schedule::Column::Status.eq("enabled"))
            .order_by_asc(schedule::Column::CreatedAt)
            .order_by_asc(schedule::Column::Id)
            .all(&self.0.db)
            .await?;
        let mut values = Vec::new();
        for model in models {
            values.push(self.schedule_value(model).await?);
        }
        Ok(values)
    }
    async fn schedule_value(&self, value: schedule::Model) -> Result<Schedule> {
        let last = run::Entity::find()
            .filter(run::Column::ScheduleId.eq(&value.id))
            .filter(run::Column::EndedAt.is_not_null())
            .order_by_desc(run::Column::EndedAt)
            .one(&self.0.db)
            .await?;
        let active = run::Entity::find()
            .filter(run::Column::ScheduleId.eq(&value.id))
            .filter(run::Column::State.is_in(["preparing", "recording", "finalizing"]))
            .count(&self.0.db)
            .await?;
        Ok(Schedule {
            id: value.id,
            revision: value.revision,
            name: value.name,
            status: value.status,
            input: decode(value.input)?,
            event: value.event,
            created_at: value.created_at,
            checked_until: value.checked_until,
            error: value
                .error
                .or_else(|| last.as_ref().and_then(|r| r.error.clone())),
            last_ended_at: last.and_then(|r| r.ended_at),
            recording: active > 0,
        })
    }
    pub async fn schedule_warning(&self) -> Result<Option<String>> {
        let model = schedule::Entity::find()
            .filter(schedule::Column::Status.eq("needs_attention"))
            .order_by_desc(schedule::Column::CreatedAt)
            .order_by_desc(schedule::Column::Id)
            .one(&self.0.db)
            .await?;
        Ok(model.map(|value| {
            format!(
                "{}: {}",
                value.name,
                value
                    .error
                    .unwrap_or_else(|| "Schedule requires attention".into())
            )
        }))
    }
    pub async fn schedule_status(
        &self,
        key: &str,
        status: &str,
        checked: i64,
        error: Option<String>,
    ) -> Result<()> {
        if !["deleted", "needs_attention", "enabled"].contains(&status) {
            return Err(Error("Invalid schedule state".into()));
        }
        let tx = self.0.db.begin().await?;
        let model = schedule::Entity::find_by_id(key)
            .one(&tx)
            .await?
            .ok_or_else(|| Error("Schedule not found".into()))?;
        if model.status == "deleted" {
            tx.rollback().await?;
            return Ok(());
        }
        let previous = model.status.clone();
        let changed = previous != status;
        let mut definition: ScheduleInput = decode(model.input.clone())?;
        let mut model = model.into_active_model();
        model.status = Set(status.into());
        model.error = Set(error.clone());
        model.checked_until = Set(checked);
        if changed {
            let revision = model.revision.clone().unwrap() + 1;
            model.revision = Set(revision);
            definition.revision = Some(revision);
            model.input = Set(json(&definition)?);
        }
        model.update(&tx).await?;
        if changed {
            append(
                &tx,
                "schedule",
                key,
                Some(&previous),
                status,
                error.as_deref().unwrap_or("schedule_deleted"),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
