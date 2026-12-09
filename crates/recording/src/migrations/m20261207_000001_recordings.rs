use super::initial::{history, meta, output, run, schedule};
use sea_orm::{DbBackend, Schema};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let schema = Schema::new(DbBackend::Sqlite);
        let mut schedules = schema.create_table_from_entity(schedule::Entity);
        schedules.check(Expr::col(Alias::new("status")).is_in([
            "enabled",
            "needs_attention",
            "deleted",
        ]));
        manager.create_table(schedules).await?;
        let mut runs = schema.create_table_from_entity(run::Entity);
        runs.foreign_key(
            ForeignKey::create()
                .from_col(Alias::new("schedule_id"))
                .to(Alias::new("recording_schedules"), Alias::new("id")),
        );
        runs.check(Expr::col(Alias::new("state")).is_in([
            "preparing",
            "recording",
            "finalizing",
            "completed",
            "failed",
            "cancelled",
            "interrupted",
        ]));
        manager.create_table(runs).await?;
        let mut outputs = schema.create_table_from_entity(output::Entity);
        outputs.foreign_key(
            ForeignKey::create()
                .from_col(Alias::new("run_id"))
                .to(Alias::new("recording_runs"), Alias::new("id")),
        );
        outputs.check(Expr::col(Alias::new("state")).is_in([
            "writing",
            "ready",
            "incomplete",
            "deleting",
            "deleted",
        ]));
        manager.create_table(outputs).await?;
        let mut histories = schema.create_table_from_entity(history::Entity);
        for (column, table) in [
            ("schedule_id", "recording_schedules"),
            ("run_id", "recording_runs"),
            ("output_id", "recording_outputs"),
        ] {
            histories.foreign_key(
                ForeignKey::create()
                    .from_col(Alias::new(column))
                    .to(Alias::new(table), Alias::new("id")),
            );
        }
        histories.check(
            Expr::col(Alias::new("schedule_id"))
                .is_not_null()
                .and(Expr::col(Alias::new("run_id")).is_null())
                .and(Expr::col(Alias::new("output_id")).is_null())
                .or(Expr::col(Alias::new("schedule_id"))
                    .is_null()
                    .and(Expr::col(Alias::new("run_id")).is_not_null())
                    .and(Expr::col(Alias::new("output_id")).is_null()))
                .or(Expr::col(Alias::new("schedule_id"))
                    .is_null()
                    .and(Expr::col(Alias::new("run_id")).is_null())
                    .and(Expr::col(Alias::new("output_id")).is_not_null())),
        );
        manager.create_table(histories).await?;
        manager
            .create_table(schema.create_table_from_entity(meta::Entity))
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("recording_output_part")
                    .table(Alias::new("recording_outputs"))
                    .col(Alias::new("run_id"))
                    .col(Alias::new("part"))
                    .unique()
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("recording_output_order")
                    .table(Alias::new("recording_outputs"))
                    .col(Alias::new("started_at"))
                    .col(Alias::new("id"))
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("recording_run_schedule")
                    .table(Alias::new("recording_runs"))
                    .col(Alias::new("schedule_id"))
                    .col(Alias::new("ended_at"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for table in [
            "recording_history",
            "recording_outputs",
            "recording_runs",
            "recording_schedules",
            "recording_meta",
        ] {
            manager
                .drop_table(Table::drop().table(Alias::new(table)).to_owned())
                .await?;
        }
        Ok(())
    }
}
