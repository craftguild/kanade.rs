use super::{Migrator, initial};
use sea_orm::{ActiveModelTrait, ConnectOptions, Database, EntityTrait, IntoActiveModel, Set};
use sea_orm_migration::MigratorTrait;

#[tokio::test]
async fn existing_audio_rows_keep_frames_history_and_the_48000_rate_after_upgrade() {
    let mut options = ConnectOptions::new("sqlite::memory:");
    options.max_connections(1);
    let db = Database::connect(options).await.unwrap();
    Migrator::up(&db, Some(1)).await.unwrap();
    initial::run::ActiveModel {
        id: Set("run".into()),
        schedule_id: Set(None),
        schedule_name: Set(None),
        request_id: Set("request".into()),
        request: Set(serde_json::json!({})),
        state: Set("completed".into()),
        created_at: Set(0),
        started_at: Set(Some(0)),
        ended_at: Set(Some(1000)),
        planned_end: Set(None),
        error: Set(None),
    }
    .insert(&db)
    .await
    .unwrap();
    initial::output::ActiveModel {
        id: Set("file".into()),
        run_id: Set("run".into()),
        part: Set(0),
        path: Set("file.wav".into()),
        state: Set("ready".into()),
        started_at: Set(0),
        frames: Set(48_000),
        bytes: Set(192_044),
    }
    .insert(&db)
    .await
    .unwrap();
    initial::history::ActiveModel {
        id: Default::default(),
        transition_id: Set("transition".into()),
        schedule_id: Set(None),
        run_id: Set(None),
        output_id: Set(Some("file".into())),
        from_state: Set(Some("writing".into())),
        to_state: Set("ready".into()),
        at: Set(1000),
        reason: Set("output_state_changed".into()),
    }
    .insert(&db)
    .await
    .unwrap();
    Migrator::up(&db, None).await.unwrap();
    Migrator::up(&db, None).await.unwrap();
    let row = crate::entities::output::Entity::find_by_id("file")
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.sample_rate, 48_000);
    assert_eq!(row.frames, 48_000);
    assert_eq!(row.state, "ready");
    assert_eq!(
        initial::history::Entity::find()
            .all(&db)
            .await
            .unwrap()
            .len(),
        1
    );
    let mut invalid = row.into_active_model();
    invalid.sample_rate = Set(0);
    assert!(
        invalid.update(&db).await.is_err(),
        "The sample rate CHECK must survive application writes"
    );
}
