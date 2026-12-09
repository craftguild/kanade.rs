#![cfg(feature = "test-source")]
use futures_util::{SinkExt, StreamExt};
use kanade_protocol::Frame;
use kanade_server::{Radio, application};
use serde_json::{Value, json};
use tokio::time::{Duration, timeout};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

struct Server {
    url: String,
    radio: Radio,
    task: tokio::task::JoinHandle<()>,
}
impl Server {
    async fn new() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let radio = Radio::new(true);
        let (app, _) = application(radio.clone(), port).unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            url: format!("http://127.0.0.1:{port}"),
            radio,
            task,
        }
    }
    async fn graphql(&self, query: &str, variables: Value) -> Value {
        reqwest::Client::new()
            .post(format!("{}/graphql", self.url))
            .json(&json!({"query": query, "variables": variables}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn command(&self, name: &str, id: &str, config: Option<Value>) -> Value {
        let (extra, argument) = if config.is_some() {
            (", $config: RfConfig!", ", config: $config")
        } else if name == "connectReceiver" {
            (", $device: String!", ", deviceId: $device")
        } else {
            ("", "")
        };
        self.graphql(&format!("mutation($id: String!{extra}) {{ {name}(streamId: $id{argument}) {{ streamId state generation centerHz sampleRateHz receivedBytes droppedBlocks history {{ id from to reason }} }} }}"),
            json!({"id": id, "device": "test-iq", "config": config})).await
    }
    async fn finish(self) {
        self.radio.shutdown().await;
        self.task.abort();
        let _ = self.task.await;
    }
}
type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

#[tokio::test]
async fn iq_delivery_waits_for_the_initial_time_based_pool() {
    let server = Server::new().await;
    let (mut socket, id) = open(&server).await;
    server.command("connectReceiver", &id, None).await;
    server.command("startReceiver", &id, None).await;
    assert!(
        timeout(Duration::from_millis(100), socket.next())
            .await
            .is_err()
    );
    assert!(Frame::parse(&iq(&mut socket).await).is_ok());
    server.finish().await;
}

#[tokio::test]
async fn source_settings_apply_gain_and_ppm_and_reject_invalid_or_removed_controls() {
    let server = Server::new().await;
    let (_socket, id) = open(&server).await;
    server.command("connectReceiver", &id, None).await;
    let query = "mutation($id:String!,$config:RfConfig!){configureReceiver(streamId:$id,config:$config){generation state ppm gainDb capabilities {tunerAgc}}}";
    let config = json!({"centerHz":80512000,"sampleRateHz":2048000,"gainDb":25.3,"ppm":-12});
    let result = server
        .graphql(query, json!({"id":id,"config":config}))
        .await;
    assert!(result["errors"].is_null(), "{result}");
    let applied = &result["data"]["configureReceiver"];
    assert_eq!(applied["ppm"], -12);
    assert_eq!(applied["gainDb"], 25.3);
    assert_eq!(applied["capabilities"]["tunerAgc"], true);
    for (field, value) in [
        ("ppm", json!(201)),
        ("directSampling", json!(2)),
        ("biasTee", json!(true)),
        ("rtlAgc", json!(true)),
    ] {
        let mut invalid = config.clone();
        invalid[field] = value;
        let rejected = server
            .graphql(query, json!({"id":id,"config":invalid}))
            .await;
        assert!(!rejected["errors"].is_null(), "{field} must be rejected");
    }
    let after = server
        .graphql(
            "query($id:String!){receiver(streamId:$id){state generation}}",
            json!({"id":id}),
        )
        .await;
    assert_eq!(after["data"]["receiver"]["state"], "ready");
    assert_eq!(
        after["data"]["receiver"]["generation"],
        applied["generation"]
    );
    server.finish().await;
}
async fn open(server: &Server) -> (Socket, String) {
    let (mut socket, _) =
        connect_async(format!("{}/stream/iq", server.url.replace("http:", "ws:")))
            .await
            .unwrap();
    let hello = socket.next().await.unwrap().unwrap().into_text().unwrap();
    let id = serde_json::from_str::<Value>(&hello).unwrap()["streamId"]
        .as_str()
        .unwrap()
        .to_owned();
    (socket, id)
}
async fn iq(socket: &mut Socket) -> Vec<u8> {
    loop {
        match timeout(Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
        {
            Message::Binary(bytes) => return bytes.to_vec(),
            Message::Ping(bytes) => socket.send(Message::Pong(bytes)).await.unwrap(),
            other => panic!("Unexpected IQ message {other:?}"),
        }
    }
}

#[tokio::test]
async fn graphql_controls_raw_iq_epochs_backpressure_and_releases_the_device() {
    let server = Server::new().await;
    let devices = server.graphql("{ devices { id } }", json!({})).await;
    assert_eq!(devices["data"]["devices"][0]["id"], "test-iq");
    let (mut socket, id) = open(&server).await;
    let (_other_socket, other) = open(&server).await;
    let connected = server.command("connectReceiver", &id, None).await;
    assert_eq!(
        connected["data"]["connectReceiver"]["state"], "ready",
        "{connected}"
    );
    assert!(server.command("connectReceiver", &other, None).await["errors"].is_null());
    let invalid = server
        .command(
            "configureReceiver",
            &id,
            Some(json!({"centerHz": -1, "sampleRateHz": 2048000, "ppm": 0})),
        )
        .await;
    assert!(!invalid["errors"].is_null());
    let configured = server
        .command(
            "configureReceiver",
            &id,
            Some(json!({"centerHz": 80512000, "sampleRateHz": 2048000, "ppm": 0})),
        )
        .await;
    assert!(configured["errors"].is_null(), "{configured}");
    let started = server.command("startReceiver", &id, None).await;
    let generation = started["data"]["startReceiver"]["generation"]
        .as_u64()
        .unwrap();
    let first = iq(&mut socket).await;
    let frame = Frame::parse(&first).unwrap();
    assert_eq!(frame.header.generation as u64, generation);
    assert_eq!(frame.iq.len(), 65536);
    assert!(frame.iq.iter().any(|sample| *sample != 127));
    let mut last = frame.header.sequence;
    for _ in 1..8 {
        last = Frame::parse(&iq(&mut socket).await)
            .unwrap()
            .header
            .sequence;
    }
    assert!(
        timeout(Duration::from_millis(150), socket.next())
            .await
            .is_err(),
        "More than eight unacknowledged IQ frames"
    );
    socket
        .send(Message::Text(
            json!({"ack": last.to_string()}).to_string().into(),
        ))
        .await
        .unwrap();
    let resumed = iq(&mut socket).await;
    assert!(Frame::parse(&resumed).unwrap().header.sequence > last + 1);
    let stopped = server.command("stopReceiver", &id, None).await;
    assert_eq!(stopped["data"]["stopReceiver"]["state"], "ready");
    let again = server.command("startReceiver", &id, None).await;
    assert!(
        again["data"]["startReceiver"]["generation"]
            .as_u64()
            .unwrap()
            > generation
    );
    socket.close(None).await.unwrap();
    for _ in 0..50 {
        let result = server.command("connectReceiver", &other, None).await;
        if result["errors"].is_null() {
            server.finish().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("IQ socket close did not release the receiver");
}

#[tokio::test]
async fn chigiri_subscription_sends_initial_state_and_mutation_transitions() {
    let server = Server::new().await;
    let (_iq, id) = open(&server).await;
    let mut request = format!("{}/graphql", server.url.replace("http:", "ws:"))
        .into_client_request()
        .unwrap();
    request.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        "graphql-transport-ws".parse().unwrap(),
    );
    request
        .headers_mut()
        .insert("Origin", server.url.parse().unwrap());
    let (mut socket, _) = connect_async(request).await.unwrap();
    socket
        .send(Message::Text(
            json!({"type": "connection_init"}).to_string().into(),
        ))
        .await
        .unwrap();
    let ack = socket.next().await.unwrap().unwrap().into_text().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&ack).unwrap()["type"],
        "connection_ack"
    );
    socket.send(Message::Text(json!({"id":"status","type":"subscribe","payload":{"query":"subscription($id: String!) { receiverEvents(streamId: $id) { state generation } }","variables":{"id":id}}}).to_string().into())).await.unwrap();
    let initial = timeout(Duration::from_secs(5), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_text()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&initial).unwrap()["payload"]["data"]["receiverEvents"]["state"],
        "disconnected"
    );
    let connected = server.command("connectReceiver", &id, None).await;
    assert!(connected["errors"].is_null());
    loop {
        let event = timeout(Duration::from_secs(5), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .into_text()
            .unwrap();
        let event: Value = serde_json::from_str(&event).unwrap();
        if event["payload"]["data"]["receiverEvents"]["state"] == "ready" {
            break;
        }
    }
    socket.close(None).await.unwrap();
    server.finish().await;
}

#[tokio::test]
async fn device_subscription_streams_initial_inventory_metadata_changes_and_removal_without_iq() {
    let server = Server::new().await;
    let mut request = format!("{}/graphql", server.url.replace("http:", "ws:"))
        .into_client_request()
        .unwrap();
    request.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        "graphql-transport-ws".parse().unwrap(),
    );
    request
        .headers_mut()
        .insert("Origin", server.url.parse().unwrap());
    let (mut socket, _) = connect_async(request).await.unwrap();
    socket
        .send(Message::Text(
            json!({"type":"connection_init"}).to_string().into(),
        ))
        .await
        .unwrap();
    assert_eq!(control_message(&mut socket).await["type"], "connection_ack");
    socket.send(Message::Text(json!({"id":"devices","type":"subscribe","payload":{"query":"subscription { deviceEvents { id name serial } }"}}).to_string().into())).await.unwrap();
    let first = control_message(&mut socket).await;
    assert_eq!(first["payload"]["data"]["deviceEvents"][0]["id"], "test-iq");
    let device = kanade_server::domain::Device {
        id: "test-iq".into(),
        name: "Updated receiver".into(),
        serial: "NEW-SERIAL".into(),
    };
    server.radio.set_test_devices(vec![device]);
    let updated = control_message(&mut socket).await;
    assert_eq!(
        updated["payload"]["data"]["deviceEvents"][0]["name"],
        "Updated receiver"
    );
    assert_eq!(
        updated["payload"]["data"]["deviceEvents"][0]["serial"],
        "NEW-SERIAL"
    );
    server.radio.set_test_devices(Vec::new());
    assert_eq!(
        control_message(&mut socket).await["payload"]["data"]["deviceEvents"],
        json!([])
    );
    socket.close(None).await.unwrap();
    server.finish().await;
}

async fn control_message(socket: &mut Socket) -> Value {
    let message = timeout(Duration::from_secs(5), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_text()
        .unwrap();
    serde_json::from_str(&message).unwrap()
}

#[tokio::test]
async fn rejects_foreign_origins_before_claiming_usb() {
    let server = Server::new().await;
    let response = reqwest::Client::new()
        .post(format!("{}/graphql", server.url))
        .header("Origin", "https://untrusted.example")
        .json(&json!({"query":"{ devices { id } }"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 403);
    assert_eq!(
        reqwest::get(format!(
            "{}/graphql?query=%7Bdevices%7Bid%7D%7D",
            server.url
        ))
        .await
        .unwrap()
        .status(),
        405
    );
    server.finish().await;
}

#[tokio::test]
async fn a_stalled_usb_source_times_out_despite_periodic_status_ticks_and_can_reconnect() {
    let server = Server::new().await;
    let (mut socket, id) = open(&server).await;
    let connected = server.graphql(
        "mutation($id:String!) { connectReceiver(streamId:$id,deviceId:\"test-stall\") {state} }",
        json!({"id": id}),
    ).await;
    assert!(connected["errors"].is_null(), "{connected}");
    server.command("startReceiver", &id, None).await;
    let failed = timeout(Duration::from_secs(6), async {
        loop {
            let value = server
                .graphql(
                    "query($id:String!) { receiver(streamId:$id) { state error } }",
                    json!({"id":id}),
                )
                .await;
            if value["data"]["receiver"]["state"] == "error" {
                break value;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("A pending USB read must not be kept alive by status ticks");
    assert!(
        failed["data"]["receiver"]["error"]
            .as_str()
            .unwrap()
            .contains("timed out")
    );
    let reconnected = server.command("connectReceiver", &id, None).await;
    assert_eq!(reconnected["data"]["connectReceiver"]["state"], "ready");
    server.command("startReceiver", &id, None).await;
    assert!(Frame::parse(&iq(&mut socket).await).is_ok());
    server.finish().await;
}
