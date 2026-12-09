mod common;
use kanade_recording::*;
#[tokio::test]
async fn initialization_lock_idempotency_history_and_restart_are_durable() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let audio = dir.path().join("audio");
    let store = Store::open(&config, &audio).await.unwrap();
    assert!(Store::open(&config, &audio).await.is_err());
    let input = common::schedule();
    let event = calendar::event(&input, store.timezone()).unwrap();
    let schedule = store
        .save_schedule(None, input, event, calendar::horizon(now()))
        .await
        .unwrap();
    let (run, fresh) = store
        .create_run(
            "unique-request",
            &common::request(),
            Some((&schedule.id, &schedule.name)),
            None,
        )
        .await
        .unwrap();
    assert!(fresh);
    let (same, fresh) = store
        .create_run(
            "unique-request",
            &common::request(),
            Some((&schedule.id, &schedule.name)),
            None,
        )
        .await
        .unwrap();
    assert!(!fresh);
    assert_eq!(same.id, run.id);
    let mut changed = common::request();
    changed.tuning.frequency += 1000;
    assert!(
        store
            .create_run(
                "unique-request",
                &changed,
                Some((&schedule.id, &schedule.name)),
                None
            )
            .await
            .is_err()
    );
    assert!(store.run_state(&run.id, "completed", None).await.is_err());
    store.run_state(&run.id, "recording", None).await.unwrap();
    let (output, path) = store
        .create_output(
            &run.id,
            0,
            80_000_000,
            kanade_recording::RecordingFormat::Wav,
            48_000,
        )
        .await
        .unwrap();
    assert!(store.delete_output(&output).await.is_err());
    assert!(path.to_string_lossy().contains("80000000/"));
    store
        .schedule_status(&schedule.id, "deleted", 0, None)
        .await
        .unwrap();
    assert!(store.schedules(0).await.unwrap().items.is_empty());
    assert_eq!(store.active_runs().await.unwrap().len(), 1);
    drop(store);
    let store = Store::open(&config, &audio).await.unwrap();
    assert_eq!(store.run(&run.id).await.unwrap().state, "interrupted");
    let rows = store.recordings(0).await.unwrap();
    assert_eq!(rows.items[0].state, "incomplete");
    assert!(store.download(&output).await.is_err());
    store.delete_output(&output).await.unwrap();
    store.delete_output(&output).await.unwrap();
    assert_eq!(store.recordings(0).await.unwrap().total, 0);
}
#[tokio::test]
async fn pagination_is_fifty_and_files_and_schedule_snapshots_survive_schedule_deletion() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("cfg"), &dir.path().join("audio"))
        .await
        .unwrap();
    let input = common::schedule();
    let event = calendar::event(&input, store.timezone()).unwrap();
    let schedule = store.save_schedule(None, input, event, 0).await.unwrap();
    let (run, _) = store
        .create_run(
            "recording",
            &common::request(),
            Some((&schedule.id, &schedule.name)),
            None,
        )
        .await
        .unwrap();
    for part in 0..51 {
        let (key, path) = store
            .create_output(
                &run.id,
                part,
                80_000_000,
                kanade_recording::RecordingFormat::Wav,
                48_000,
            )
            .await
            .unwrap();
        std::fs::write(path, b"test").unwrap();
        store.output_state(&key, "ready", 48_000, 4).await.unwrap();
    }
    assert_eq!(store.recordings(0).await.unwrap().items.len(), 50);
    assert_eq!(store.recordings(1).await.unwrap().items.len(), 1);
    let last = store.recordings(1).await.unwrap().items[0].id.clone();
    store.delete_output(&last).await.unwrap();
    let page = store.recordings(1).await.unwrap();
    assert_eq!(page.page, 0);
    assert_eq!(page.total, 50);
    store
        .schedule_status(&schedule.id, "deleted", 0, None)
        .await
        .unwrap();
    assert_eq!(
        page.items[0].schedule_name.as_deref(),
        Some("Morning radio")
    );
    let key = &page.items[0].id;
    let path = store.download(key).await.unwrap();
    assert!(path.exists());
    store.delete_output(key).await.unwrap();
    assert!(!path.exists());
    assert!(
        store
            .create_output(
                "missing-run",
                0,
                80_000_000,
                kanade_recording::RecordingFormat::Wav,
                48_000
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn schedule_creation_retries_do_not_duplicate_and_status_changes_keep_edit_revisions_current()
{
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("cfg"), &dir.path().join("audio"))
        .await
        .unwrap();
    let mut input = common::schedule();
    input.request_id = Some(id());
    let event = calendar::event(&input, store.timezone()).unwrap();
    let schedule = store
        .save_schedule(None, input.clone(), event.clone(), 0)
        .await
        .unwrap();
    let same = store
        .save_schedule(None, input, event.clone(), 0)
        .await
        .unwrap();
    assert_eq!(same.id, schedule.id);
    assert_eq!(store.schedules(0).await.unwrap().total, 1);
    store
        .schedule_status(&same.id, "needs_attention", 0, Some("Conflict".into()))
        .await
        .unwrap();
    let current = store.schedule(&same.id).await.unwrap();
    assert_eq!(current.input.revision, Some(current.revision));
    assert!(
        store
            .schedule_warning()
            .await
            .unwrap()
            .unwrap()
            .contains("Conflict")
    );
    let restored = store
        .save_schedule(Some(&current.id), current.input, event, 0)
        .await
        .unwrap();
    assert_eq!(restored.status, "enabled");
    assert_eq!(restored.revision, 3);
    assert!(store.schedule_warning().await.unwrap().is_none());
}
