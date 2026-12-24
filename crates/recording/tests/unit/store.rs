use super::*;
use crate::entities::{history, run, schedule};
use sea_orm::IntoActiveModel;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder,
    sea_query::{Alias, Table},
};
fn request() -> crate::RecordRequest {
    serde_json::from_value(serde_json::json!({"deviceId":"test-iq","deviceName":"Test","tuning":{"frequency":80000000,"mode":"wfm","bandwidth":150000,"emphasis":50,"squelch":-80,"squelchMode":"off","audioMode":"auto","noiseReduction":false,"highPass":0,"lowPass":0,"iqCorrection":true,"invertIq":false},"source":{"gainDb":null,"ppm":0},"encoding":{"format":"WAV","bitrateMode":"vbr","bitrate":192,"quality":2,"compression":5}})).unwrap()
}
fn schedule_input(start: &str, frequency: &str, until: Option<&str>) -> crate::ScheduleInput {
    crate::ScheduleInput {
        request_id: None,
        name: "Schedule visibility".into(),
        request: request(),
        revision: None,
        calendar: serde_json::from_value(serde_json::json!({
            "start":start,"frequency":frequency,"interval":1,"weekdays":[],
            "monthDay":null,"nth":null,"until":until,"durationMinutes":60
        }))
        .unwrap(),
    }
}
async fn save_visibility_schedule(store: &Store, input: crate::ScheduleInput) -> crate::Schedule {
    let event = crate::calendar::event(&input, store.timezone()).unwrap();
    store.save_schedule(None, input, event, 0).await.unwrap()
}
#[tokio::test]
async fn legacy_recording_settings_reopen_and_retry_without_new_history() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("config");
    let audio = directory.path().join("audio");
    let store = Store::open(&config, &audio).await.unwrap();
    let mut input = schedule_input("2028-06-03T09:00:00", "once", None);
    input.request.encoding.format = crate::RecordingFormat::Flac;
    let scheduled = save_visibility_schedule(&store, input).await;
    let request = &scheduled.input.request;
    let owner = Some((scheduled.id.as_str(), scheduled.name.as_str()));
    let (recording, _) = store
        .create_run("legacy-request", request, owner, None)
        .await
        .unwrap();
    store
        .run_state(&recording.id, "failed", None)
        .await
        .unwrap();

    let mut legacy_run = run::Entity::find_by_id(&recording.id)
        .one(&store.0.db)
        .await
        .unwrap()
        .unwrap()
        .into_active_model();
    let mut snapshot = json(request).unwrap();
    assert_eq!(snapshot["encoding"]["format"], "FLAC");
    snapshot["encoding"]["format"] = "flac".into();
    let tuning = snapshot["tuning"].as_object_mut().unwrap();
    tuning.remove("audioMode");
    tuning.insert("stereo".into(), false.into());
    let mono: crate::RecordRequest = decode(snapshot.clone()).unwrap();
    assert_eq!(mono.tuning.audio_mode, kanade_dsp::AudioMode::Mono);
    snapshot["tuning"]["stereo"] = true.into();
    legacy_run.request = Set(snapshot);
    legacy_run.update(&store.0.db).await.unwrap();

    let mut legacy_schedule = schedule::Entity::find_by_id(&scheduled.id)
        .one(&store.0.db)
        .await
        .unwrap()
        .unwrap()
        .into_active_model();
    let mut snapshot = json(&scheduled.input).unwrap();
    snapshot["request"]["encoding"]["format"] = "flac".into();
    let tuning = snapshot["request"]["tuning"].as_object_mut().unwrap();
    tuning.remove("audioMode");
    tuning.insert("stereo".into(), true.into());
    legacy_schedule.input = Set(snapshot);
    legacy_schedule.update(&store.0.db).await.unwrap();

    let history_count = history::Entity::find().count(&store.0.db).await.unwrap();
    drop(store);
    let store = Store::open(&config, &audio).await.unwrap();
    let decoded = store.schedule(&scheduled.id).await.unwrap();
    assert_eq!(decoded.input.request, *request);
    let unchanged = store
        .save_schedule(Some(&scheduled.id), decoded.input, decoded.event, 0)
        .await
        .unwrap();
    assert_eq!(unchanged.revision, scheduled.revision);
    let (same, created) = store
        .create_run("legacy-request", request, owner, None)
        .await
        .unwrap();
    assert!(!created);
    assert_eq!(same.id, recording.id);
    assert_eq!(
        history::Entity::find().count(&store.0.db).await.unwrap(),
        history_count
    );
}
#[tokio::test]
async fn expired_schedules_are_hidden_without_removing_records_history_or_audio() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(
        &directory.path().join("config"),
        &directory.path().join("audio"),
    )
    .await
    .unwrap();
    let at = crate::calendar::start_time("2028-06-02T00:00:00", store.timezone()).unwrap();
    let once =
        save_visibility_schedule(&store, schedule_input("2028-06-01T09:00:00", "once", None)).await;
    let finite = save_visibility_schedule(
        &store,
        schedule_input("2028-06-01T09:00:00", "daily", Some("2028-06-01T23:59:59")),
    )
    .await;
    let indefinite = save_visibility_schedule(
        &store,
        schedule_input("2028-06-01T09:00:00", "yearly", None),
    )
    .await;
    let future =
        save_visibility_schedule(&store, schedule_input("2028-06-03T09:00:00", "once", None)).await;
    let listed = store.schedules_at(0, at - 1).await.unwrap();
    assert!(listed.items.iter().any(|s| s.id == finite.id));
    assert!(!listed.items.iter().any(|s| s.id == once.id));
    assert_eq!(store.next_schedule_expiry(at - 1).await.unwrap(), Some(at));
    let (run, _) = store
        .create_run(
            "active-expired",
            &request(),
            Some((&once.id, &once.name)),
            Some(at - 1),
        )
        .await
        .unwrap();
    store.run_state(&run.id, "recording", None).await.unwrap();
    let (output, path) = store
        .create_output(&run.id, 0, 80_000_000, crate::RecordingFormat::Wav, 48_000)
        .await
        .unwrap();
    std::fs::write(&path, b"retained audio").unwrap();
    store
        .output_state(&output, "ready", 48_000, 14)
        .await
        .unwrap();
    for state in ["recording", "finalizing"] {
        store.run_state(&run.id, state, None).await.unwrap();
        let listed = store.schedules_at(0, at).await.unwrap();
        assert_eq!(listed.total, 3);
        assert!(listed.items.iter().any(|s| s.id == once.id && s.recording));
        assert!(listed.items.iter().all(|s| s.id != finite.id));
    }
    store.run_state(&run.id, "completed", None).await.unwrap();
    let history_before = history::Entity::find().all(&store.0.db).await.unwrap();
    let listed = store.schedules_at(0, at).await.unwrap();
    assert_eq!(listed.total, 2);
    assert!(
        listed
            .items
            .iter()
            .all(|s| s.id == indefinite.id || s.id == future.id)
    );
    assert_eq!(store.schedule(&once.id).await.unwrap().status, "enabled");
    assert_eq!(store.schedule(&finite.id).await.unwrap().status, "enabled");
    assert_eq!(store.run(&run.id).await.unwrap().state, "completed");
    assert_eq!(
        std::fs::read(store.download(&output).await.unwrap()).unwrap(),
        b"retained audio"
    );
    assert_eq!(
        history::Entity::find().all(&store.0.db).await.unwrap(),
        history_before
    );
}
#[tokio::test]
async fn schedule_expiration_filters_before_counting_and_clamping_pages() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(
        &directory.path().join("config"),
        &directory.path().join("audio"),
    )
    .await
    .unwrap();
    let at = crate::calendar::start_time("2028-06-02T00:00:00", store.timezone()).unwrap();
    for _ in 0..51 {
        save_visibility_schedule(&store, schedule_input("2028-06-03T09:00:00", "once", None)).await;
    }
    let expired =
        save_visibility_schedule(&store, schedule_input("2028-06-01T23:00:00", "once", None)).await;
    let first = store.schedules_at(0, at - 1).await.unwrap();
    assert_eq!(first.total, 52);
    let first = store.schedules_at(0, at).await.unwrap();
    assert_eq!(first.total, 51);
    assert_eq!(first.items.len(), 50);
    assert!(first.items.iter().all(|s| s.id != expired.id));
    let second = store.schedules_at(99, at).await.unwrap();
    assert_eq!(second.page, 1);
    assert_eq!(second.total, 51);
    assert_eq!(second.items.len(), 1);
    assert!(first.items.iter().all(|s| s.id != second.items[0].id));
    let empty = store.schedules_at(99, at + 7 * 86_400_000).await.unwrap();
    assert_eq!((empty.total, empty.page, empty.items.len()), (0, 0, 0));
}
#[tokio::test]
async fn current_state_and_append_only_history_commit_together_and_retries_do_not_duplicate_events()
{
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(
        &directory.path().join("config ? custom"),
        &directory.path().join("audio"),
    )
    .await
    .unwrap();
    let (recording, _) = store
        .create_run("recording", &request(), None, None)
        .await
        .unwrap();
    store
        .run_state(&recording.id, "recording", None)
        .await
        .unwrap();
    store
        .run_state(&recording.id, "recording", None)
        .await
        .unwrap();
    assert!(
        store
            .run_state(&recording.id, "completed", None)
            .await
            .is_err()
    );
    let entries = history::Entity::find()
        .filter(history::Column::RunId.eq(&recording.id))
        .order_by_asc(history::Column::Id)
        .all(&store.0.db)
        .await
        .unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].from_state, None);
    assert_eq!(entries[1].from_state.as_deref(), Some("preparing"));
    assert_ne!(entries[0].transition_id, entries[1].transition_id);
    // A missing history destination simulates a persistence failure after the state update.
    // The product operation must roll the state back rather than report a history-free success.
    store
        .0
        .db
        .execute(
            &Table::drop()
                .table(Alias::new("recording_history"))
                .to_owned(),
        )
        .await
        .unwrap();
    assert!(
        store
            .run_state(&recording.id, "finalizing", None)
            .await
            .is_err()
    );
    assert_eq!(store.run(&recording.id).await.unwrap().state, "recording");
    let mut invalid = run::Entity::find_by_id(&recording.id)
        .one(&store.0.db)
        .await
        .unwrap()
        .unwrap()
        .into_active_model();
    invalid.state = Set("invalid_state".into());
    assert!(invalid.update(&store.0.db).await.is_err());
}
#[tokio::test]
async fn a_failed_unlink_retains_retryable_deletion_state() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(
        &directory.path().join("config"),
        &directory.path().join("audio"),
    )
    .await
    .unwrap();
    let (recording, _) = store
        .create_run("recording", &request(), None, None)
        .await
        .unwrap();
    let (id, path) = store
        .create_output(
            &recording.id,
            0,
            80_000_000,
            crate::RecordingFormat::Wav,
            48_000,
        )
        .await
        .unwrap();
    std::fs::create_dir(&path).unwrap();
    store.output_state(&id, "ready", 48000, 0).await.unwrap();
    assert!(store.delete_output(&id).await.is_err());
    assert_eq!(
        store.recordings(0).await.unwrap().items[0].state,
        "deleting"
    );
    std::fs::remove_dir(path).unwrap();
    store.delete_output(&id).await.unwrap();
    assert_eq!(store.recordings(0).await.unwrap().total, 0);
}

#[tokio::test]
async fn schedule_bundle_changes_are_rejected_without_revision_or_history_changes() {
    let directory = tempfile::tempdir().unwrap();
    let store = Store::open(
        &directory.path().join("config"),
        &directory.path().join("audio"),
    )
    .await
    .unwrap();
    let input = crate::ScheduleInput {
        request_id: None, name: "Confirmed station".into(), request: request(), revision: None,
        calendar: serde_json::from_value(serde_json::json!({"start":"2028-06-01T09:00:00","frequency":"once","interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":60})).unwrap(),
    };
    let event = crate::calendar::event(&input, store.timezone()).unwrap();
    let original = store
        .save_schedule(None, input, event.clone(), 0)
        .await
        .unwrap();
    let baseline = history::Entity::find()
        .all(&store.0.db)
        .await
        .unwrap()
        .len();
    for change in 0..7 {
        let mut input = original.input.clone();
        match change {
            0 => input.name = "Other name".into(),
            1 => input.request.device_id = "test-iq-other".into(),
            2 => input.request.tuning.frequency += 100_000,
            3 => input.request.source.ppm += 1,
            4 => input.request.encoding.format = crate::RecordingFormat::Mp3,
            5 => input.request_id = Some(crate::id()),
            _ => input.request.tuning.audio_mode = kanade_dsp::AudioMode::ForceStereo,
        }
        let error = store
            .save_schedule(Some(&original.id), input, event.clone(), 0)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("Only recording dates"));
        let unchanged = store.schedule(&original.id).await.unwrap();
        assert_eq!(unchanged.revision, original.revision);
        assert_eq!(
            serde_json::to_value(&unchanged.input).unwrap(),
            serde_json::to_value(&original.input).unwrap()
        );
    }
    assert_eq!(
        history::Entity::find()
            .all(&store.0.db)
            .await
            .unwrap()
            .len(),
        baseline
    );
    let mut input = original.input.clone();
    input.calendar.duration_minutes = 90;
    let mut event = crate::calendar::event(&input, store.timezone()).unwrap();
    event["uid"] = original.event["uid"].clone();
    let changed = store
        .save_schedule(Some(&original.id), input, event.clone(), 0)
        .await
        .unwrap();
    assert_eq!(changed.revision, original.revision + 1);
    assert_eq!(changed.input.request, original.input.request);
    assert_eq!(changed.input.calendar.duration_minutes, 90);
    store
        .save_schedule(Some(&changed.id), changed.input, event, 0)
        .await
        .unwrap();
    assert_eq!(
        history::Entity::find()
            .all(&store.0.db)
            .await
            .unwrap()
            .len(),
        baseline + 1
    );
}
