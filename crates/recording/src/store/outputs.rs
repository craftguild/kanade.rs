use super::{Store, history::append};
use crate::{Error, Page, Recording, Result, entities::output, id, now};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, Set, TransactionTrait,
};
use std::path::PathBuf;
impl Store {
    pub async fn create_output(
        &self,
        run: &str,
        part: i32,
        frequency: u32,
        format: crate::RecordingFormat,
        sample_rate: u32,
    ) -> Result<(String, PathBuf)> {
        if sample_rate == 0 {
            return Err(Error("Invalid recording sample rate".into()));
        }
        let key = id();
        let started = now();
        let extension = format.extension();
        let path = format!("{frequency}/{}-{key}.{extension}", started / 1000);
        let tx = self.0.db.begin().await?;
        output::ActiveModel {
            id: Set(key.clone()),
            run_id: Set(run.into()),
            part: Set(part),
            path: Set(path.clone()),
            state: Set("writing".into()),
            started_at: Set(started),
            frames: Set(0),
            sample_rate: Set(i64::from(sample_rate)),
            bytes: Set(0),
        }
        .insert(&tx)
        .await?;
        append(&tx, "output", &key, None, "writing", "output_created").await?;
        tx.commit().await?;
        let path = self.0.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap())?;
        Ok((key, path))
    }
    pub async fn output_state(
        &self,
        key: &str,
        state: &str,
        frames: i64,
        bytes: i64,
    ) -> Result<()> {
        let tx = self.0.db.begin().await?;
        let model = output::Entity::find_by_id(key)
            .one(&tx)
            .await?
            .ok_or_else(|| Error("Recording data not found".into()))?;
        let previous = model.state.clone();
        if previous == state {
            tx.rollback().await?;
            return Ok(());
        }
        if !matches!(
            (previous.as_str(), state),
            ("writing", "ready" | "incomplete")
                | ("ready" | "incomplete", "deleting")
                | ("deleting", "deleted")
        ) {
            return Err(Error("Invalid recording file transition".into()));
        }
        let mut model = model.into_active_model();
        model.state = Set(state.into());
        model.frames = Set(frames);
        model.bytes = Set(bytes);
        model.update(&tx).await?;
        append(
            &tx,
            "output",
            key,
            Some(&previous),
            state,
            "output_state_changed",
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
    pub async fn recordings(&self, page: u64) -> Result<Page<Recording>> {
        let query = output::Entity::find().filter(output::Column::State.ne("deleted"));
        let total = query.clone().count(&self.0.db).await?;
        let page = page.min(total.saturating_sub(1) / 50);
        let files = query
            .order_by_desc(output::Column::StartedAt)
            .order_by_desc(output::Column::Id)
            .offset(page * 50)
            .limit(50)
            .all(&self.0.db)
            .await?;
        let mut items = Vec::new();
        for f in files {
            let run = self.run(&f.run_id).await?;
            items.push(Recording {
                error: run.error,
                id: f.id,
                run_id: f.run_id,
                started_at: f.started_at,
                frequency: run.request.tuning.frequency,
                duration: f.frames as f64 / f.sample_rate as f64,
                bytes: f.bytes,
                device_name: run.request.device_name,
                schedule_name: run.schedule_name,
                format: run.request.encoding.format,
                state: f.state,
            });
        }
        Ok(Page { items, total, page })
    }
    pub async fn incomplete_outputs(&self, run_id: &str) -> Result<()> {
        let files = output::Entity::find()
            .filter(output::Column::RunId.eq(run_id))
            .filter(output::Column::State.eq("writing"))
            .all(&self.0.db)
            .await?;
        for file in files {
            self.output_state(&file.id, "incomplete", file.frames, file.bytes)
                .await?;
        }
        Ok(())
    }
    pub async fn download(&self, key: &str) -> Result<PathBuf> {
        let model = output::Entity::find_by_id(key)
            .one(&self.0.db)
            .await?
            .filter(|v| v.state == "ready")
            .ok_or_else(|| Error("Recording is not ready for download".into()))?;
        Ok(self.0.root.join(model.path))
    }
    pub async fn delete_output(&self, key: &str) -> Result<()> {
        let model = output::Entity::find_by_id(key)
            .one(&self.0.db)
            .await?
            .ok_or_else(|| Error("Recording data not found".into()))?;
        if model.state == "deleted" {
            return Ok(());
        }
        if model.state == "writing" {
            return Err(Error("Stop the recording before deleting its data".into()));
        }
        if model.state != "deleting" {
            self.output_state(key, "deleting", model.frames, model.bytes)
                .await?;
        }
        for path in [
            self.0.root.join(&model.path),
            self.0.root.join(&model.path).with_extension(format!(
                "{}.part",
                std::path::Path::new(&model.path)
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
            )),
        ] {
            if let Err(e) = std::fs::remove_file(path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e.into());
            }
        }
        self.output_state(key, "deleted", model.frames, model.bytes)
            .await
    }
}
