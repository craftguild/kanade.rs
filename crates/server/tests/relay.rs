#![cfg(feature = "test-source")]
use futures_util::{SinkExt, StreamExt};
use kanade_protocol::Frame;
use kanade_server::{Radio, Relay, relay_application, source_application};
use serde_json::{Value, json};
use std::time::Duration;
use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Servers {
    source: String,
    ui: String,
    radio: Radio,
    relay: Relay,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}
impl Servers {
    async fn new() -> Self {
        let source = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let source_port = source.local_addr().unwrap().port();
        let radio = Radio::new(true);
        let (app, _) = source_application(radio.clone(), source_port).unwrap();
        let source_task = tokio::spawn(async move {
            axum::serve(source, app).await.unwrap();
        });
        let source_url = format!("http://127.0.0.1:{source_port}");
        let ui = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ui_port = ui.local_addr().unwrap().port();
        let (app, relay) = relay_application(&source_url, ui_port).unwrap();
        let ui_task = tokio::spawn(async move {
            axum::serve(ui, app).await.unwrap();
        });
        Self {
            source: source_url,
            ui: format!("http://127.0.0.1:{ui_port}"),
            radio,
            relay,
            tasks: vec![source_task, ui_task],
        }
    }
    async fn graphql(&self, query: &str, variables: Value) -> Value {
        reqwest::Client::new()
            .post(format!("{}/graphql", self.ui))
            .json(&json!({ "query": query, "variables": variables }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn command(&self, name: &str, id: &str, rf: Option<Value>) -> Value {
        let (extra, arg) = if name == "connectReceiver" {
            (",$device:String!", ",deviceId:$device")
        } else if rf.is_some() {
            (",$rf:RfConfig!", ",config:$rf")
        } else {
            ("", "")
        };
        let result = self.graphql(&format!("mutation($id:String!{extra}){{{name}(streamId:$id{arg}){{state generation centerHz ppm gainDb}}}}"), json!({ "id": id, "device": "test-iq", "rf": rf })).await;
        assert!(result["errors"].is_null(), "{result}");
        result["data"][name].clone()
    }
    async fn open(&self) -> (Socket, String) {
        let (mut socket, _) =
            connect_async(format!("{}/stream/iq", self.ui.replace("http:", "ws:")))
                .await
                .unwrap();
        let value = text(&mut socket).await;
        (socket, value["streamId"].as_str().unwrap().to_owned())
    }
    async fn released(&self, id: &str) {
        timeout(Duration::from_secs(3), async {
            while self.radio.session(id).is_ok() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("relay did not release upstream session");
    }
    async fn finish(self) {
        self.relay.shutdown();
        self.radio.shutdown().await;
        for task in self.tasks {
            task.abort();
            let _ = task.await;
        }
    }
}
async fn text(socket: &mut Socket) -> Value {
    let message = timeout(Duration::from_secs(3), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(message.to_text().unwrap()).unwrap()
}
async fn iq(socket: &mut Socket) -> Vec<u8> {
    loop {
        match timeout(Duration::from_secs(3), socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
        {
            Message::Binary(bytes) => {
                let sequence = Frame::parse(&bytes).unwrap().header.sequence;
                socket
                    .send(Message::Text(
                        json!({ "ack": sequence.to_string() }).to_string().into(),
                    ))
                    .await
                    .unwrap();
                return bytes.to_vec();
            }
            Message::Ping(bytes) => socket.send(Message::Pong(bytes)).await.unwrap(),
            message => panic!("unexpected I/Q message: {message:?}"),
        }
    }
}

#[tokio::test]
async fn native_source_relay_preserves_control_subscriptions_iq_and_acknowledgements() {
    let servers = Servers::new().await;
    let inventory = servers
        .graphql("{devices{id name serial}}", json!({}))
        .await;
    assert_eq!(inventory["data"]["devices"][0]["id"], "test-iq");
    let (mut socket, id) = servers.open().await;
    let mut request = format!("{}/graphql", servers.ui.replace("http:", "ws:"))
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("Origin", servers.ui.parse().unwrap());
    request.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        "graphql-transport-ws".parse().unwrap(),
    );
    let (mut status, _) = connect_async(request).await.unwrap();
    status
        .send(Message::Text(
            json!({"type":"connection_init"}).to_string().into(),
        ))
        .await
        .unwrap();
    assert_eq!(text(&mut status).await["type"], "connection_ack");
    status.send(Message::Text(json!({"id":"status","type":"subscribe","payload":{"query":"subscription($id:String!){receiverEvents(streamId:$id){state generation}}","variables":{"id":id}}}).to_string().into())).await.unwrap();
    assert_eq!(
        text(&mut status).await["payload"]["data"]["receiverEvents"]["state"],
        "disconnected"
    );
    servers.command("connectReceiver", &id, None).await;
    let rf = json!({"centerHz":100512000,"sampleRateHz":2048000,"gainDb":23.4,"ppm":6});
    let configured = servers
        .command("configureReceiver", &id, Some(rf.clone()))
        .await;
    assert_eq!(configured["centerHz"], 100512000);
    assert_eq!(configured["gainDb"], 23.4);
    assert_eq!(configured["ppm"], 6);
    let started = servers.command("startReceiver", &id, None).await;
    loop {
        let event = text(&mut status).await;
        if event["payload"]["data"]["receiverEvents"]["state"] == "receiving" {
            break;
        }
    }
    for _ in 0..12 {
        let bytes = iq(&mut socket).await;
        let frame = Frame::parse(&bytes).unwrap();
        assert_eq!(frame.header.center_hz, 100512000);
        assert_eq!(
            frame.header.generation as u64,
            started["generation"].as_u64().unwrap()
        );
    }
    let changed = servers
        .command(
            "configureReceiver",
            &id,
            Some(json!({"centerHz":120512000,"sampleRateHz":2048000,"gainDb":23.4,"ppm":-4})),
        )
        .await;
    timeout(Duration::from_secs(3), async {
        loop {
            let bytes = iq(&mut socket).await;
            let frame = Frame::parse(&bytes).unwrap();
            if frame.header.generation as u64 == changed["generation"].as_u64().unwrap() {
                assert_eq!(frame.header.center_hz, 120512000);
                break;
            }
        }
    })
    .await
    .unwrap();
    socket.close(None).await.unwrap();
    servers.released(&id).await;
    servers.finish().await;
}

#[tokio::test]
async fn relay_shutdown_and_upstream_loss_end_sessions_without_silent_restart() {
    let servers = Servers::new().await;
    let (mut socket, id) = servers.open().await;
    servers.command("connectReceiver", &id, None).await;
    servers.command("startReceiver", &id, None).await;
    iq(&mut socket).await;
    servers.relay.shutdown();
    servers.released(&id).await;
    servers.finish().await;

    let servers = Servers::new().await;
    let (mut socket, id) = servers.open().await;
    servers.command("connectReceiver", &id, None).await;
    servers.command("startReceiver", &id, None).await;
    iq(&mut socket).await;
    servers.radio.shutdown().await;
    timeout(Duration::from_secs(3), async {
        while let Some(Ok(message)) = socket.next().await {
            if matches!(message, Message::Close(_)) {
                break;
            }
        }
    })
    .await
    .expect("upstream loss was not propagated");
    servers.released(&id).await;
    servers.finish().await;
}

#[tokio::test]
async fn native_source_rejects_browser_origins_and_relay_rejects_invalid_upstreams() {
    let servers = Servers::new().await;
    let client = reqwest::Client::new();
    assert_eq!(
        client.get(&servers.source).send().await.unwrap().status(),
        404
    );
    assert_eq!(
        client
            .post(format!("{}/graphql", servers.source))
            .header("Origin", "http://evil.test")
            .json(&json!({"query":"{devices{id}}"}))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        client
            .post(format!("{}/graphql", servers.ui))
            .header("Origin", "http://evil.test")
            .json(&json!({"query":"{devices{id}}"}))
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    for address in [
        "file:///tmp/source",
        "https://receiver:8080",
        "http://user:pass@receiver:8080",
        "http://receiver:8080/path",
        "http://receiver:8080/?target=x",
    ] {
        assert!(relay_application(address, 8080).is_err());
    }
    servers.finish().await;
    let unused = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let source_port = unused.local_addr().unwrap().port();
    drop(unused);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (app, relay) = relay_application(&format!("127.0.0.1:{source_port}"), port).unwrap();
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    assert_eq!(
        client
            .post(format!("http://127.0.0.1:{port}/graphql"))
            .json(&json!({"query":"{devices{id}}"}))
            .send()
            .await
            .unwrap()
            .status(),
        502
    );
    relay.shutdown();
    task.abort();
    let _ = task.await;
}

async fn tune(servers: &Servers, id: &str, frequency: u32) -> Value {
    servers.graphql("mutation($id:String!,$channel:ChannelConfig!){tuneReceiver(streamId:$id,channel:$channel){state generation centerHz controller subscriberCount tuningMinHz tuningMaxHz revision history{id}}}", json!({"id":id,"channel":{"frequencyHz":frequency,"bandwidthHz":200000}})).await
}
async fn snapshot(servers: &Servers, id: &str) -> Value {
    servers.graphql("query($id:String!){receiver(streamId:$id){state generation centerHz controller subscriberCount tuningMinHz tuningMaxHz revision history{id}}}", json!({"id":id})).await["data"]["receiver"].clone()
}
#[tokio::test]
async fn shared_reception_rejects_conflicts_isolates_slow_listeners_and_transfers_control() {
    let servers = Servers::new().await;
    let (mut slow, first) = servers.open().await;
    let (mut fast, second) = servers.open().await;
    servers.command("connectReceiver", &first, None).await;
    assert!(tune(&servers, &first, 80_000_000).await["errors"].is_null());
    let started = servers.command("startReceiver", &first, None).await;
    let single = snapshot(&servers, &first).await;
    assert_eq!(single["subscriberCount"], 1);
    assert_eq!(single["tuningMinHz"], 100_000);
    assert_eq!(single["tuningMaxHz"], 1_766_000_000);
    servers.command("connectReceiver", &second, None).await;
    assert_eq!(snapshot(&servers, &second).await["controller"], false);
    assert!(tune(&servers, &second, 80_700_000).await["errors"].is_null());
    let shared = servers.command("startReceiver", &second, None).await;
    assert_eq!(
        shared["generation"], started["generation"],
        "joining must not restart USB"
    );
    let before = snapshot(&servers, &first).await;
    assert_eq!(before["subscriberCount"], 2);
    assert_eq!(before["tuningMinHz"], 78_788_000);
    assert_eq!(before["tuningMaxHz"], 82_612_000);
    let conflict = tune(&servers, &second, 90_000_000).await;
    assert!(
        conflict["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("78088000..81912000")
    );
    let rejected_rf = servers.graphql("mutation($id:String!,$rf:RfConfig!){configureReceiver(streamId:$id,config:$rf){generation}}",json!({"id":second,"rf":{"centerHz":80512000,"sampleRateHz":2400000,"ppm":4}})).await;
    assert!(
        rejected_rf["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("another session")
    );
    let after = snapshot(&servers, &first).await;
    assert_eq!(after["generation"], before["generation"]);
    assert_eq!(after["centerHz"], before["centerHz"]);
    assert_eq!(
        after["history"], before["history"],
        "rejection must not append successful transitions"
    );
    // The first listener never acknowledges. The second still receives beyond its peer's 8-frame limit.
    for _ in 0..16 {
        let bytes = iq(&mut fast).await;
        let frame = Frame::parse(&bytes).unwrap();
        assert_eq!(frame.header.sample_rate, 2_400_000);
        assert_eq!(
            frame.header.generation as u64,
            started["generation"].as_u64().unwrap()
        );
    }
    let mut last = 0;
    for _ in 0..8 {
        match timeout(Duration::from_secs(3), slow.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
        {
            Message::Binary(bytes) => last = Frame::parse(&bytes).unwrap().header.sequence,
            message => panic!("unexpected I/Q message {message:?}"),
        }
    }
    assert!(
        timeout(Duration::from_millis(80), slow.next())
            .await
            .is_err()
    );
    slow.send(Message::Text(
        json!({"ack":last.to_string()}).to_string().into(),
    ))
    .await
    .unwrap();
    assert!(Frame::parse(&iq(&mut slow).await).unwrap().header.sequence > last);
    slow.close(None).await.unwrap();
    servers.released(&first).await;
    let promoted = snapshot(&servers, &second).await;
    assert_eq!(promoted["controller"], true);
    assert_eq!(promoted["subscriberCount"], 1);
    assert_eq!(promoted["tuningMinHz"], 100_000);
    assert_eq!(promoted["tuningMaxHz"], 1_766_000_000);
    assert_eq!(promoted["state"], "receiving");
    assert_eq!(promoted["generation"], started["generation"]);
    iq(&mut fast).await;
    let changed = servers
        .command(
            "configureReceiver",
            &second,
            Some(json!({"centerHz":80512000,"sampleRateHz":2400000,"ppm":4})),
        )
        .await;
    assert_eq!(changed["ppm"], 4);
    assert!(changed["generation"].as_u64().unwrap() > started["generation"].as_u64().unwrap());
    fast.close(None).await.unwrap();
    servers.released(&second).await;
    let (_socket, third) = servers.open().await;
    servers.command("connectReceiver", &third, None).await;
    assert_eq!(snapshot(&servers, &third).await["controller"], true);
    servers.finish().await;
}

#[tokio::test]
async fn any_subscriber_can_request_centering_and_the_source_recalculates_for_every_channel() {
    let servers = Servers::new().await;
    let (_first_socket, first) = servers.open().await;
    let (_second_socket, second) = servers.open().await;
    servers.command("connectReceiver", &first, None).await;
    assert!(tune(&servers, &first, 80_000_000).await["errors"].is_null());
    servers.command("startReceiver", &first, None).await;
    servers.command("connectReceiver", &second, None).await;
    assert!(tune(&servers, &second, 81_900_000).await["errors"].is_null());
    servers.command("startReceiver", &second, None).await;
    let before = snapshot(&servers, &first).await;
    let centered = servers.command("centerReceiver", &second, None).await;
    assert_eq!(
        centered["centerHz"], 80_956_000,
        "closest center that retains both 200 kHz channels"
    );
    let changed = snapshot(&servers, &first).await;
    assert_eq!(changed["centerHz"], centered["centerHz"]);
    assert_eq!(changed["generation"], centered["generation"]);
    assert!(changed["generation"].as_u64().unwrap() > before["generation"].as_u64().unwrap());
    assert_eq!(changed["state"], "receiving");
    assert_eq!(changed["subscriberCount"], 2);
    assert_eq!(changed["tuningMinHz"], before["tuningMinHz"]);
    servers.command("disconnectReceiver", &second, None).await;
    let single = servers.command("centerReceiver", &first, None).await;
    assert_eq!(single["centerHz"], 80_000_000);
    let repeated = servers.command("centerReceiver", &first, None).await;
    assert_eq!(
        single["generation"], repeated["generation"],
        "repeated centering must not restart capture"
    );
    servers.finish().await;
}
