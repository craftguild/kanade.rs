mod common;
use kanade_recording::{
    capture::{Outcome, STOP_NORMAL, record},
    codec::iq::{CONTEXT_NAME, DATA_NAME, META_NAME},
    *,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::Read,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};
use tokio::{
    runtime::Handle,
    sync::mpsc,
    time::{Duration, timeout},
};

async fn written(directory: &Path, bytes: u64) {
    timeout(Duration::from_secs(5), async {
        loop {
            let ready = std::fs::read_dir(directory.join("80000000"))
                .ok()
                .is_some_and(|entries| {
                    entries
                        .flatten()
                        .any(|e| e.metadata().is_ok_and(|m| m.len() >= bytes + 512))
                });
            if ready {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}
fn contents(path: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = tar::Archive::new(std::fs::File::open(path).unwrap());
    archive
        .entries()
        .unwrap()
        .map(|e| {
            let mut entry = e.unwrap();
            let name = entry.path().unwrap().to_string_lossy().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn raw_capture_preserves_every_byte_and_rf_context_independent_of_audio_processing() {
    let dir = tempfile::tempdir().unwrap();
    let audio = dir.path().join("data");
    let store = Store::open(&dir.path().join("config"), &audio)
        .await
        .unwrap();
    let mut request = common::schedule().request;
    request.encoding.format = RecordingFormat::Iq;
    request.tuning.noise_reduction = true;
    request.tuning.invert_iq = true;
    request.tuning.high_pass = 1000.;
    request.tuning.low_pass = 5000.;
    request.tuning.decimation = 4;
    let (run, _) = store
        .create_run("raw-byte-fidelity", &request, None, None)
        .await
        .unwrap();
    let stop = Arc::new(AtomicU8::new(0));
    let (tx, rx) = mpsc::channel(4);
    let task = {
        let (store, run, stop, handle) =
            (store.clone(), run.clone(), stop.clone(), Handle::current());
        tokio::task::spawn_blocking(move || record(store, run, rx, stop, handle))
    };
    let bytes: Vec<_> = (0..40_006).map(|n| ((n * 73 + 19) % 256) as u8).collect();
    for data in bytes.chunks(20_004) {
        tx.send(CaptureBlock {
            data: Arc::new(data.to_vec()),
            sample_rate: 2_000_000,
            center_hz: 80_200_000,
            generation: 17,
        })
        .await
        .unwrap();
    }
    written(&audio, bytes.len() as u64).await;
    stop.store(STOP_NORMAL, Ordering::Release);
    drop(tx);
    assert_eq!(task.await.unwrap().unwrap(), Outcome::Completed);
    store.run_state(&run.id, "completed", None).await.unwrap();
    let files = store.recordings(0).await.unwrap();
    assert_eq!(files.total, 1);
    let row = &files.items[0];
    assert_eq!(row.format, RecordingFormat::Iq);
    assert!((row.duration - bytes.len() as f64 / 4_000_000.).abs() < 1e-12);
    let path = store.download(&row.id).await.unwrap();
    assert_eq!(path.extension().unwrap(), "sigmf");
    let members = contents(&path);
    assert_eq!(members.len(), 3);
    assert_eq!(members[DATA_NAME], bytes);
    let sigmf: Value = serde_json::from_slice(&members[META_NAME]).unwrap();
    assert_eq!(sigmf["global"]["core:datatype"], "cu8");
    assert_eq!(sigmf["global"]["core:sample_rate"], 2_000_000);
    assert_eq!(sigmf["captures"][0]["core:frequency"], 80_200_000);
    assert_eq!(
        sigmf["annotations"][0]["core:sample_count"],
        bytes.len() / 2
    );
    let metadata: codec::iq::Metadata = serde_json::from_slice(&members[CONTEXT_NAME]).unwrap();
    assert_eq!(metadata.request, request);
    assert_eq!(metadata.capture.generation, 17);
    assert_eq!(metadata.sample_offset, 0);
    assert_eq!(metadata.sample_count, bytes.len() as u64 / 2);
    assert_eq!(row.bytes, std::fs::metadata(&path).unwrap().len() as i64);
    store.delete_output(&row.id).await.unwrap();
    store.delete_output(&row.id).await.unwrap();
    assert!(!path.exists());
    assert_eq!(store.recordings(0).await.unwrap().total, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_capture_change_fails_without_appending_different_rf_data_and_preserves_the_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let audio = dir.path().join("data");
    let store = Store::open(&dir.path().join("config"), &audio)
        .await
        .unwrap();
    let mut request = common::schedule().request;
    request.encoding.format = RecordingFormat::Iq;
    let (run, _) = store
        .create_run("raw-generation", &request, None, None)
        .await
        .unwrap();
    let (tx, rx) = mpsc::channel(4);
    let task = {
        let (store, run, handle) = (store.clone(), run.clone(), Handle::current());
        tokio::task::spawn_blocking(move || {
            record(store, run, rx, Arc::new(AtomicU8::new(0)), handle)
        })
    };
    let data = vec![33; 24_000];
    tx.send(CaptureBlock {
        data: Arc::new(data.clone()),
        sample_rate: 2_400_000,
        center_hz: 80_000_000,
        generation: 7,
    })
    .await
    .unwrap();
    written(&audio, data.len() as u64).await;
    tx.send(CaptureBlock {
        data: Arc::new(vec![222; 24_000]),
        sample_rate: 2_400_000,
        center_hz: 80_000_000,
        generation: 8,
    })
    .await
    .unwrap();
    drop(tx);
    let error = task.await.unwrap().unwrap_err();
    assert!(error.to_string().contains("Capture configuration changed"));
    store
        .run_state(&run.id, "failed", Some(error.to_string()))
        .await
        .unwrap();
    let row = &store.recordings(0).await.unwrap().items[0];
    assert_eq!(row.state, "ready");
    assert!(row.error.is_some());
    assert_eq!(
        contents(&store.download(&row.id).await.unwrap())[DATA_NAME],
        data
    );
}
