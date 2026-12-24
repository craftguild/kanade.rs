use super::{Store, decode, history::append, json};
use crate::{
    Error, RecordRequest, Result, Run,
    entities::{output, run},
    id, now,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
impl Store {
    pub async fn create_run(
        &self,
        request_id: &str,
        request: &RecordRequest,
        schedule: Option<(&str, &str)>,
        planned_end: Option<i64>,
    ) -> Result<(Run, bool)> {
        request.validate()?;
        let tx = self.0.db.begin().await?;
        if let Some(old) = run::Entity::find()
            .filter(run::Column::RequestId.eq(request_id))
            .one(&tx)
            .await?
        {
            let old = run_value(old)?;
            if old.request != *request || old.schedule_id.as_deref() != schedule.map(|s| s.0) {
                return Err(Error(
                    "A recording request ID cannot be reused with different settings".into(),
                ));
            }
            tx.rollback().await?;
            return Ok((old, false));
        }
        let key = id();
        let model = run::ActiveModel {
            id: Set(key.clone()),
            schedule_id: Set(schedule.map(|v| v.0.to_owned())),
            schedule_name: Set(schedule.map(|v| v.1.to_owned())),
            request_id: Set(request_id.into()),
            request: Set(json(request)?),
            state: Set("preparing".into()),
            created_at: Set(now()),
            started_at: Set(None),
            ended_at: Set(None),
            planned_end: Set(planned_end),
            error: Set(None),
        }
        .insert(&tx)
        .await?;
        append(&tx, "run", &key, None, "preparing", "recording_requested").await?;
        tx.commit().await?;
        Ok((run_value(model)?, true))
    }
    pub async fn run(&self, key: &str) -> Result<Run> {
        run_value(
            run::Entity::find_by_id(key)
                .one(&self.0.db)
                .await?
                .ok_or_else(|| Error("Recording not found".into()))?,
        )
    }
    pub async fn active_runs(&self) -> Result<Vec<Run>> {
        run::Entity::find()
            .filter(run::Column::State.is_in(["preparing", "recording", "finalizing"]))
            .order_by_asc(run::Column::CreatedAt)
            .all(&self.0.db)
            .await?
            .into_iter()
            .map(run_value)
            .collect()
    }
    pub async fn run_state(&self, key: &str, state: &str, reason: Option<String>) -> Result<()> {
        let tx = self.0.db.begin().await?;
        let model = run::Entity::find_by_id(key)
            .one(&tx)
            .await?
            .ok_or_else(|| Error("Recording not found".into()))?;
        if model.state == state {
            tx.rollback().await?;
            return Ok(());
        }
        let previous = model.state.clone();
        let allowed = match previous.as_str() {
            "preparing" => ["recording", "failed", "cancelled", "interrupted"].contains(&state),
            "recording" => ["finalizing", "failed", "interrupted"].contains(&state),
            "finalizing" => ["completed", "failed", "interrupted"].contains(&state),
            _ => false,
        };
        if !allowed {
            return Err(Error(format!(
                "Cannot change recording from {previous} to {state}"
            )));
        }
        let mut model = model.into_active_model();
        model.state = Set(state.into());
        model.error = Set(reason.clone());
        if state == "recording" {
            model.started_at = Set(Some(now()));
        }
        if ["completed", "failed", "cancelled", "interrupted"].contains(&state) {
            model.ended_at = Set(Some(now()));
        }
        model.update(&tx).await?;
        append(
            &tx,
            "run",
            key,
            Some(&previous),
            state,
            reason.as_deref().unwrap_or("recording_progress"),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn run_deadline(&self, key: &str, end: Option<i64>) -> Result<()> {
        let tx = self.0.db.begin().await?;
        let model = run::Entity::find_by_id(key)
            .one(&tx)
            .await?
            .ok_or_else(|| Error("Recording not found".into()))?;
        if model.planned_end == end || !["preparing", "recording"].contains(&model.state.as_str()) {
            tx.rollback().await?;
            return Ok(());
        }
        let state = model.state.clone();
        let mut model = model.into_active_model();
        model.planned_end = Set(end);
        model.update(&tx).await?;
        append(
            &tx,
            "run",
            key,
            Some(&state),
            &state,
            "recording_deadline_changed",
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn last_failure(&self) -> Result<Option<Run>> {
        run::Entity::find()
            .filter(run::Column::State.is_in(["failed", "interrupted"]))
            .filter(run::Column::Error.is_not_null())
            .order_by_desc(run::Column::EndedAt)
            .order_by_desc(run::Column::Id)
            .one(&self.0.db)
            .await?
            .map(run_value)
            .transpose()
    }
    pub async fn recover(&self) -> Result<()> {
        for run in self.active_runs().await? {
            self.run_state(
                &run.id,
                "interrupted",
                Some("Server stopped during recording; recording was not resumed.".into()),
            )
            .await?;
        }
        let files = output::Entity::find()
            .filter(output::Column::State.is_in(["writing", "deleting"]))
            .all(&self.0.db)
            .await?;
        for file in files {
            if file.state == "deleting" {
                if let Err(error) = self.delete_output(&file.id).await {
                    tracing::warn!(output=%file.id,%error,"pending recording deletion can be retried");
                }
            } else {
                self.output_state(&file.id, "incomplete", file.frames, file.bytes)
                    .await?;
            }
        }
        Ok(())
    }
}
fn run_value(v: run::Model) -> Result<Run> {
    Ok(Run {
        client_request_id: v.request_id.strip_prefix("manual:").map(str::to_owned),
        id: v.id,
        schedule_id: v.schedule_id,
        schedule_name: v.schedule_name,
        request: decode(v.request)?,
        state: v.state,
        started_at: v.started_at,
        ended_at: v.ended_at,
        planned_end: v.planned_end,
        error: v.error,
    })
}
