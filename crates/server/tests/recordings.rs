#![cfg(feature = "test-source")]
use futures_util::{SinkExt, StreamExt};
use kanade_server::{Radio, application, relay_application};
use serde_json::{Value, json};
use tokio::time::{Duration, timeout};
struct Server {
    url: String,
    radio: Radio,
    store: kanade_recording::Store,
    task: tokio::task::JoinHandle<()>,
    _directory: tempfile::TempDir,
}
impl Server {
    async fn new() -> Self {
        Self::with_schedule(None).await
    }
    async fn with_schedule(
        seed: Option<fn(&kanade_recording::Store) -> kanade_recording::ScheduleInput>,
    ) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let directory = tempfile::tempdir().unwrap();
        let store = kanade_recording::Store::open(
            &directory.path().join("config"),
            &directory.path().join("audio"),
        )
        .await
        .unwrap();
        if let Some(seed) = seed {
            let input = seed(&store);
            let event = kanade_recording::calendar::event(&input, store.timezone()).unwrap();
            store.save_schedule(None, input, event, 0).await.unwrap();
        }
        let radio = Radio::new(true);
        radio.enable_recordings(store.clone()).await.unwrap();
        let (app, _) = application(radio.clone(), port).unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            url: format!("http://127.0.0.1:{port}"),
            radio,
            store,
            task,
            _directory: directory,
        }
    }
    async fn call(&self, query: &str, variables: Value) -> Value {
        call(&self.url, query, variables).await
    }
    async fn finish(self) {
        self.radio.shutdown().await;
        self.task.abort();
    }
}
#[tokio::test]
async fn next_start_uses_the_validated_reservation_plan_and_disabled_schedules_have_none() {
    let server = Server::with_schedule(Some(|store| {
        let future = (kanade_recording::now() / 1000 + 86_400) * 1000;
        let local = jiff::Timestamp::from_millisecond(future)
            .unwrap()
            .to_zoned(jiff::tz::TimeZone::get(store.timezone()).unwrap())
            .datetime()
            .to_string();
        serde_json::from_value(json!({"name":"Next daily recording","revision":null,
            "request":request(80_000_000),"calendar":{"start":local,"frequency":"daily",
            "interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":1}})).unwrap()
    })).await;
    let query = "{recordingSchedules(page:0){items{id status configuration nextStartAt}}}";
    let data = server.call(query, json!({})).await;
    let item = &data["recordingSchedules"]["items"][0];
    let input: kanade_recording::ScheduleInput =
        serde_json::from_str(item["configuration"].as_str().unwrap()).unwrap();
    let expected =
        kanade_recording::calendar::start_time(&input.calendar.start, server.store.timezone())
            .unwrap();
    let actual = chrono::DateTime::parse_from_rfc3339(item["nextStartAt"].as_str().unwrap())
        .unwrap()
        .timestamp_millis();
    assert_eq!(actual, expected, "Choose the earliest future occurrence");
    server
        .store
        .schedule_status(
            item["id"].as_str().unwrap(),
            "needs_attention",
            0,
            Some("Conflict".into()),
        )
        .await
        .unwrap();
    let disabled = server.call(query, json!({})).await;
    assert_eq!(
        disabled["recordingSchedules"]["items"][0]["status"],
        "needs_attention"
    );
    assert!(disabled["recordingSchedules"]["items"][0]["nextStartAt"].is_null());
    server.finish().await;
}
#[tokio::test]
async fn idle_schedule_expiration_publishes_a_graphql_subscription_and_retains_the_record() {
    use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
    let server = Server::with_schedule(Some(|store| {
        let local = jiff::Timestamp::from_millisecond(kanade_recording::now() - 55_000)
            .unwrap().to_zoned(jiff::tz::TimeZone::get(store.timezone()).unwrap())
            .datetime().to_string();
        serde_json::from_value(json!({"name":"Elapsed at restart","revision":null,
            "request":request(80_000_000),"calendar":{"start":local,"frequency":"once",
            "interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":1}})).unwrap()
    })).await;
    let original = server
        .call(
            "{recordingSchedules(page:0){total items{id nextStartAt}}}",
            json!({}),
        )
        .await;
    assert_eq!(original["recordingSchedules"]["total"], 1);
    assert!(original["recordingSchedules"]["items"][0]["nextStartAt"].is_null());
    let key = original["recordingSchedules"]["items"][0]["id"]
        .as_str()
        .unwrap();
    let mut request = (server.url.replace("http:", "ws:") + "/graphql")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Origin", server.url.parse().unwrap());
    request.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        "graphql-transport-ws".parse().unwrap(),
    );
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    socket
        .send(Message::Text(
            json!({"type":"connection_init"}).to_string().into(),
        ))
        .await
        .unwrap();
    let ack: Value =
        serde_json::from_str(&socket.next().await.unwrap().unwrap().into_text().unwrap()).unwrap();
    assert_eq!(ack["type"], "connection_ack");
    socket
        .send(Message::Text(
            json!({"id":"expiry","type":"subscribe","payload":{
        "query":"subscription{recordingEvents{revision activeRuns{id}}}"}})
            .to_string()
            .into(),
        ))
        .await
        .unwrap();
    timeout(Duration::from_secs(12), async {
        let mut events = 0;
        loop {
            let message = socket.next().await.unwrap().unwrap();
            if !message.is_text() {
                continue;
            }
            let value: Value = serde_json::from_str(&message.into_text().unwrap()).unwrap();
            assert_eq!(value["type"], "next", "{value}");
            assert_eq!(
                value["payload"]["data"]["recordingEvents"]["activeRuns"],
                json!([])
            );
            events += 1;
            let list = server
                .call("{recordingSchedules(page:0){total}}", json!({}))
                .await;
            if list["recordingSchedules"]["total"] == 0 {
                assert!(events >= 2, "Expected an initial and an expiration event");
                break;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(server.store.schedule(key).await.unwrap().status, "enabled");
    drop(socket);
    server.finish().await;
}
async fn call(url: &str, query: &str, variables: Value) -> Value {
    let response: Value = reqwest::Client::new()
        .post(format!("{url}/graphql"))
        .json(&json!({"query":query,"variables":variables}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(response.get("errors").is_none(), "{response}");
    response["data"].clone()
}
fn request(frequency: u32) -> Value {
    json!({"deviceId":"test-iq","deviceName":"Test I/Q","tuning":{"frequency":frequency,"mode":"wfm","bandwidth":150000,"emphasis":50,"squelch":-80,"squelchMode":"off","decimation":0,"audioMode":"auto","noiseReduction":true,"highPass":0,"lowPass":15000,"iqCorrection":true,"invertIq":false},"source":{"gainDb":null,"ppm":0},"encoding":{"format":"WAV","bitrateMode":"vbr","bitrate":192,"quality":2,"compression":5}})
}
async fn start(server: &Server, config: Value) -> String {
    let request_id = uuid::Uuid::new_v4().to_string();
    let result = server.call("mutation($c:RecordingRequestInput!,$r:String!){startRecording(configuration:$c,requestId:$r){id clientRequestId deviceName state}}",json!({"c":config,"r":request_id})).await;
    assert_eq!(result["startRecording"]["clientRequestId"], request_id);
    assert!(
        result["startRecording"]["deviceName"]
            .as_str()
            .is_some_and(|name| !name.is_empty())
    );
    result["startRecording"]["id"].as_str().unwrap().into()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn typed_iq_format_rejects_unknown_values_and_downloads_the_raw_archive_through_relay() {
    let server = Server::new().await;
    let mut input = request(80_000_000);
    input["encoding"]["format"] = json!("UNKNOWN");
    let rejected: Value = reqwest::Client::new().post(format!("{}/graphql",server.url))
        .json(&json!({"query":"mutation($c:RecordingRequestInput!,$r:String!){startRecording(configuration:$c,requestId:$r){id}}",
            "variables":{"c":input,"r":uuid::Uuid::new_v4().to_string()}}))
        .send().await.unwrap().json().await.unwrap();
    assert!(rejected["errors"].as_array().is_some_and(|e| !e.is_empty()));
    assert!(server.store.active_runs().await.unwrap().is_empty());
    input["encoding"]["format"] = json!("IQ");
    let key = start(&server, input).await;
    wait_recording(&server, &key).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":key}),
        )
        .await;
    let files = server
        .call(
            "{recordings(page:0){items{id format duration state}}}",
            json!({}),
        )
        .await;
    let file = &files["recordings"]["items"][0];
    assert_eq!(file["format"], "IQ");
    assert_eq!(file["state"], "ready");
    assert!(file["duration"].as_f64().unwrap() > 0.0);
    let id = file["id"].as_str().unwrap();
    let stored = std::fs::read(server.store.download(id).await.unwrap()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (app, relay) = relay_application(&server.url, port).unwrap();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let url = format!("http://127.0.0.1:{port}");
    let response = reqwest::Client::new()
        .get(format!("{url}/recordings/{id}/download"))
        .header("Range", "bytes=0-1023")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 206);
    assert!(
        response.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .ends_with(".sigmf\"")
    );
    let bytes = response.bytes().await.unwrap();
    assert_eq!(bytes.as_ref(), &stored[..1024]);
    assert!(bytes.starts_with(b"capture.sigmf-data"));
    assert_eq!(&bytes[257..262], b"ustar");
    call(
        &url,
        "mutation($id:String!){deleteRecording(id:$id)}",
        json!({"id":id}),
    )
    .await;
    assert_eq!(server.store.recordings(0).await.unwrap().total, 0);
    relay.shutdown();
    task.abort();
    server.finish().await;
}
async fn wait_recording(server: &Server, key: &str) {
    timeout(Duration::from_secs(10), async {
        loop {
            let value = server
                .call("{recordingStatus{activeRuns{id state}}}", json!({}))
                .await;
            if value["recordingStatus"]["activeRuns"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == key && r["state"] == "recording")
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn server_records_without_browser_sessions_and_streams_downloads_through_relay() {
    let server = Server::new().await;
    let key = start(&server, request(80_000_000)).await;
    wait_recording(&server, &key).await;
    tokio::time::sleep(Duration::from_millis(450)).await;
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":key}),
        )
        .await;
    let files = server
        .call(
            "{recordings(page:0){total items{id duration state}}}",
            json!({}),
        )
        .await;
    assert_eq!(files["recordings"]["total"], 1);
    let file = &files["recordings"]["items"][0];
    assert_eq!(file["state"], "ready");
    assert!(file["duration"].as_f64().unwrap() > 0.);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (app, relay) = relay_application(&server.url, port).unwrap();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let relay_url = format!("http://127.0.0.1:{port}");
    let id = file["id"].as_str().unwrap();
    let response = reqwest::Client::new()
        .get(format!("{relay_url}/recordings/{id}/download"))
        .header("Range", "bytes=0-43")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 206);
    let bytes = response.bytes().await.unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(bytes.len(), 44);
    call(
        &relay_url,
        "mutation($id:String!){deleteRecording(id:$id)}",
        json!({"id":id}),
    )
    .await;
    assert_eq!(
        server.call("{recordings(page:0){total}}", json!({})).await["recordings"]["total"],
        0
    );
    relay.shutdown();
    task.abort();
    server.finish().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn recording_preempts_distant_listener_restores_it_and_locks_shared_source_controls() {
    let server = Server::new().await;
    let (mut socket, _) =
        tokio_tungstenite::connect_async(server.url.replace("http:", "ws:") + "/stream/iq")
            .await
            .unwrap();
    let hello: Value =
        serde_json::from_str(&socket.next().await.unwrap().unwrap().into_text().unwrap()).unwrap();
    let stream = hello["streamId"].as_str().unwrap();
    server
        .call(
            "mutation($id:String!){connectReceiver(streamId:$id,deviceId:\"test-iq\"){state}}",
            json!({"id":stream}),
        )
        .await;
    server.call("mutation($id:String!){tuneReceiver(streamId:$id,channel:{frequencyHz:90000000,bandwidthHz:150000}){state} startReceiver(streamId:$id){state}}",json!({"id":stream})).await;
    let key = start(&server, request(80_000_000)).await;
    wait_recording(&server, &key).await;
    let status = server
        .call(
            "query($id:String!){receiver(streamId:$id){state recordingLocked suspensionReason}}",
            json!({"id":stream}),
        )
        .await;
    assert_eq!(status["receiver"]["state"], "suspended");
    assert_eq!(status["receiver"]["recordingLocked"], true);
    assert!(status["receiver"]["suspensionReason"].is_string());
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":key}),
        )
        .await;
    let status = server
        .call(
            "query($id:String!){receiver(streamId:$id){state recordingLocked}}",
            json!({"id":stream}),
        )
        .await;
    assert_eq!(status["receiver"]["state"], "receiving");
    assert_eq!(status["receiver"]["recordingLocked"], false);
    drop(socket);
    server.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn separate_devices_record_independently_and_incompatible_source_settings_are_rejected() {
    let server = Server::new().await;
    server.radio.set_test_devices(vec![
        kanade_server::domain::Device {
            id: "test-iq".into(),
            name: "First receiver".into(),
            serial: "FIRST".into(),
        },
        kanade_server::domain::Device {
            id: "test-iq-second".into(),
            name: "Second receiver".into(),
            serial: "SECOND".into(),
        },
    ]);
    let first = start(&server, request(80_000_000)).await;
    wait_recording(&server, &first).await;
    let mut second = request(110_000_000);
    second["deviceId"] = json!("test-iq-second");
    let second = start(&server, second).await;
    wait_recording(&server, &second).await;
    let status = server
        .call("{recordingStatus{activeRuns{id state}}}", json!({}))
        .await;
    assert_eq!(
        status["recordingStatus"]["activeRuns"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let mut incompatible = request(80_000_000);
    incompatible["source"]["ppm"] = json!(1);
    let response:Value=reqwest::Client::new().post(format!("{}/graphql",server.url)).json(&json!({"query":"mutation($c:RecordingRequestInput!,$r:String!){startRecording(configuration:$c,requestId:$r){id}}","variables":{"c":incompatible,"r":uuid::Uuid::new_v4().to_string()}})).send().await.unwrap().json().await.unwrap();
    assert!(
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("RF reservation")
    );
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":first}),
        )
        .await;
    let status = server
        .call("{recordingStatus{activeRuns{id state}}}", json!({}))
        .await;
    assert_eq!(
        status["recordingStatus"]["activeRuns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(status["recordingStatus"]["activeRuns"][0]["id"], second);
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":second}),
        )
        .await;
    let files = server
        .call("{recordings(page:0){total items{state error}}}", json!({}))
        .await;
    assert_eq!(files["recordings"]["total"], 2);
    assert!(
        files["recordings"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["state"] == "ready" && f["error"].is_null())
    );
    server.finish().await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reservations_update_the_manual_cutoff_and_reject_overlapping_distant_frequencies() {
    let server = Server::new().await;
    let manual = start(&server, request(80_000_000)).await;
    wait_recording(&server, &manual).await;
    let timezone =
        server.call("{recordingStatus{timezone}}", json!({})).await["recordingStatus"]["timezone"]
            .as_str()
            .unwrap()
            .to_owned();
    let due = kanade_recording::now() + 3_600_000;
    let local = jiff::Timestamp::from_millisecond(due)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::get(&timezone).unwrap())
        .datetime()
        .to_string();
    let config = json!({"name":"Reserved programme","revision":null,"request":request(90_000_000),"calendar":{"start":local,"frequency":"once","interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":60}});
    let saved = server
        .call(
            "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id}}",
            json!({"c":config}),
        )
        .await;
    let status = server
        .call("{recordingStatus{activeRuns{id plannedEnd}}}", json!({}))
        .await;
    let end = status["recordingStatus"]["activeRuns"][0]["plannedEnd"]
        .as_str()
        .unwrap();
    assert!(
        (chrono::DateTime::parse_from_rfc3339(end)
            .unwrap()
            .timestamp_millis()
            - due)
            .abs()
            < 1000
    );
    let mut conflict = config.clone();
    conflict["name"] = json!("Distant conflict");
    conflict["request"] = request(100_000_000);
    let response:Value=reqwest::Client::new().post(format!("{}/graphql",server.url)).json(&json!({"query":"mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id}}","variables":{"c":conflict}})).send().await.unwrap().json().await.unwrap();
    assert!(
        response["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("conflicts")
    );
    server
        .call(
            "mutation($id:String!){deleteRecordingSchedule(id:$id)}",
            json!({"id":saved["createRecordingSchedule"]["id"]}),
        )
        .await;
    let status = server
        .call("{recordingStatus{activeRuns{plannedEnd}}}", json!({}))
        .await;
    assert!(status["recordingStatus"]["activeRuns"][0]["plannedEnd"].is_null());
    server
        .call(
            "mutation($id:String!){stopRecording(id:$id)}",
            json!({"id":manual}),
        )
        .await;
    server.finish().await;
}

#[tokio::test]
async fn shutdown_cancels_open_download_bodies_without_deleting_the_recording() {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let server = Server::new().await;
    let config = serde_json::from_value(request(80_000_000)).unwrap();
    let (run, _) = server
        .store
        .create_run("download-shutdown", &config, None, None)
        .await
        .unwrap();
    let (file, path) = server
        .store
        .create_output(
            &run.id,
            0,
            80_000_000,
            kanade_recording::RecordingFormat::Wav,
            48_000,
        )
        .await
        .unwrap();
    std::fs::File::create(&path)
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    server
        .store
        .output_state(&file, "ready", 48_000, 64 * 1024 * 1024)
        .await
        .unwrap();
    for state in ["recording", "finalizing", "completed"] {
        server.store.run_state(&run.id, state, None).await.unwrap();
    }
    let port = reqwest::Url::parse(&server.url).unwrap().port().unwrap();
    let (app, _) = application(server.radio.clone(), port).unwrap();
    let response = app
        .oneshot(
            Request::builder()
                .uri(format!("/recordings/{file}/download"))
                .header("Host", format!("127.0.0.1:{port}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let mut direct = response.into_body().into_data_stream();
    assert!(!direct.next().await.unwrap().unwrap().is_empty());
    let (app, relay) = relay_application(&server.url, 8899).unwrap();
    let response = app
        .oneshot(
            Request::builder()
                .uri(format!("/recordings/{file}/download"))
                .header("Host", "127.0.0.1:8899")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let mut relayed = response.into_body().into_data_stream();
    assert!(!relayed.next().await.unwrap().unwrap().is_empty());
    relay.shutdown();
    assert!(
        timeout(Duration::from_secs(2), relayed.next())
            .await
            .unwrap()
            .is_none()
    );
    server.radio.shutdown().await;
    assert!(
        timeout(Duration::from_secs(2), direct.next())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        std::fs::metadata(server.store.download(&file).await.unwrap())
            .unwrap()
            .len(),
        64 * 1024 * 1024
    );
    server.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn scheduled_recording_rechecks_device_identity_at_execution() {
    let server = Server::new().await;
    let zone = server.store.timezone();
    let local = jiff::Timestamp::from_millisecond(kanade_recording::now() + 1500)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::get(zone).unwrap())
        .datetime()
        .to_string();
    let config = json!({"name":"Identity guard","revision":null,"request":request(80_000_000),"calendar":{"start":local,"frequency":"once","interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":1}});
    server
        .call(
            "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id}}",
            json!({"c":config}),
        )
        .await;
    server.radio.set_test_devices(vec![
        kanade_server::domain::Device {
            id: "test-iq".into(),
            name: "First".into(),
            serial: "DUPLICATE".into(),
        },
        kanade_server::domain::Device {
            id: "test-iq".into(),
            name: "Second".into(),
            serial: "DUPLICATE".into(),
        },
    ]);
    timeout(Duration::from_secs(5), async {
        loop {
            let state = server
                .call(
                    "{recordingStatus{lastFailure{error clientRequestId}}}",
                    json!({}),
                )
                .await;
            if let Some(error) = state["recordingStatus"]["lastFailure"]["error"].as_str() {
                assert!(error.contains("ambiguous"));
                assert!(state["recordingStatus"]["lastFailure"]["clientRequestId"].is_null());
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        server.call("{recordings(page:0){total}}", json!({})).await["recordings"]["total"],
        0
    );
    server.finish().await;
}

#[tokio::test]
async fn calendar_updates_work_offline_and_cannot_change_the_stored_bundle() {
    let server = Server::new().await;
    let config = json!({"name":"Fixed station","revision":null,"request":request(80_000_000),"calendar":{"start":"2028-06-01T09:00:00","frequency":"once","interval":1,"weekdays":[],"monthDay":null,"nth":null,"until":null,"durationMinutes":60}});
    let created = server
        .call(
            "mutation($c:RecordingScheduleInput!){createRecordingSchedule(configuration:$c){id configuration}}",
            json!({"c":config}),
        )
        .await;
    let key = created["createRecordingSchedule"]["id"].as_str().unwrap();
    let original: Value = serde_json::from_str(
        created["createRecordingSchedule"]["configuration"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    server.radio.set_test_devices(Vec::new());
    let mut input = original.clone();
    input["calendar"]["durationMinutes"] = json!(90);
    let updated = server.call("mutation($id:String!,$c:RecordingScheduleInput!){updateRecordingSchedule(id:$id,configuration:$c){revision configuration}}",json!({"id":key,"c":input})).await;
    let saved: Value = serde_json::from_str(
        updated["updateRecordingSchedule"]["configuration"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(saved["request"], original["request"]);
    assert_eq!(saved["calendar"]["durationMinutes"], 90);
    for change in 0..4 {
        let mut input = saved.clone();
        match change {
            0 => input["name"] = json!("Renamed"),
            1 => input["request"]["tuning"]["frequency"] = json!(81_000_000),
            2 => input["request"]["source"]["ppm"] = json!(5),
            _ => input["request"]["encoding"]["format"] = json!("MP3"),
        }
        let result: Value = reqwest::Client::new().post(format!("{}/graphql",server.url))
            .json(&json!({"query":"mutation($id:String!,$c:RecordingScheduleInput!){updateRecordingSchedule(id:$id,configuration:$c){id}}","variables":{"id":key,"c":input}}))
            .send().await.unwrap().json().await.unwrap();
        assert!(
            result["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains("Only recording dates")
        );
    }
    let unchanged = server.store.schedule(key).await.unwrap();
    assert_eq!(
        unchanged.revision as i64,
        updated["updateRecordingSchedule"]["revision"]
            .as_i64()
            .unwrap()
    );
    assert_eq!(serde_json::to_value(unchanged.input).unwrap(), saved);
    server.finish().await;
}
