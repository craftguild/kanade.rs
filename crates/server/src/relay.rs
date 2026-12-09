use crate::admission::{self, Admission};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State, WebSocketUpgrade},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, protocol::WebSocketConfig};

#[path = "relay_ws.rs"]
mod sockets;
const CONTROL_LIMIT: usize = 1_048_576;
type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone)]
struct Upstream {
    address: reqwest::Url,
    client: reqwest::Client,
    downloads: reqwest::Client,
    shutdown: watch::Receiver<bool>,
}

pub struct Relay {
    shutdown: watch::Sender<bool>,
}
impl Relay {
    pub fn shutdown(&self) {
        self.shutdown.send_replace(true);
    }
}

pub fn relay_application(address: &str, port: u16) -> Result<(Router, Relay), Error> {
    let raw = if address.contains("://") {
        address.to_owned()
    } else {
        format!("http://{address}")
    };
    let address = reqwest::Url::parse(&raw)?;
    if address.scheme() != "http"
        || address.host_str().is_none()
        || address.port_or_known_default().is_none()
        || !address.username().is_empty()
        || address.password().is_some()
        || address.path() != "/"
        || address.query().is_some()
        || address.fragment().is_some()
    {
        return Err(
            "Upstream must be an HTTP host:port without credentials, path, query or fragment"
                .into(),
        );
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let (shutdown, receive) = watch::channel(false);
    let state = Upstream {
        address,
        client,
        downloads: reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()?,
        shutdown: receive,
    };
    let app = Router::new()
        .route("/runtime/config.json", get(crate::ui_configuration))
        .route("/graphql", post(control).get(graphql_socket))
        .route("/stream/iq", get(iq_socket))
        .route("/recordings/{id}/download", get(recording_download))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(state)
        .layer(axum::middleware::from_fn(move |request, next| {
            admission::guard(request, next, Admission::Browser(port))
        }));
    Ok((app, Relay { shutdown }))
}

async fn control(State(upstream): State<Upstream>, body: Bytes) -> Response {
    match forward_control(&upstream, body).await {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(upstream = %upstream.address, %error, "upstream control request failed");
            (StatusCode::BAD_GATEWAY, "Upstream receiver unavailable").into_response()
        }
    }
}

async fn forward_control(upstream: &Upstream, body: Bytes) -> Result<Response, Error> {
    if *upstream.shutdown.borrow() {
        return Err("Relay is shutting down".into());
    }
    let mut response = upstream
        .client
        .post(upstream.address.join("/graphql")?)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await?;
    let status = response.status();
    let content_type = response.headers().get(header::CONTENT_TYPE).cloned();
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > CONTROL_LIMIT {
            return Err("Upstream control response exceeded the limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut response = Response::builder().status(status);
    if let Some(value) = content_type {
        response = response.header(header::CONTENT_TYPE, value);
    }
    Ok(response.body(Body::from(bytes))?)
}

async fn graphql_socket(State(upstream): State<Upstream>, ws: WebSocketUpgrade) -> Response {
    socket(upstream, ws, true).await
}
async fn iq_socket(State(upstream): State<Upstream>, ws: WebSocketUpgrade) -> Response {
    socket(upstream, ws, false).await
}

async fn socket(upstream: Upstream, ws: WebSocketUpgrade, graphql: bool) -> Response {
    if *upstream.shutdown.borrow() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let path = if graphql { "/graphql" } else { "/stream/iq" };
    let mut address = upstream.address.join(path).unwrap();
    address.set_scheme("ws").unwrap();
    let mut request = address.as_str().into_client_request().unwrap();
    if graphql {
        request.headers_mut().insert(
            "sec-websocket-protocol",
            "graphql-transport-ws".parse().unwrap(),
        );
    }
    let limit = if graphql {
        CONTROL_LIMIT
    } else {
        kanade_protocol::HEADER_LEN + kanade_protocol::MAX_SAMPLES * 2
    };
    let config = WebSocketConfig::default()
        .write_buffer_size(0)
        .max_write_buffer_size(limit + 1024)
        .max_message_size(Some(limit))
        .max_frame_size(Some(limit));
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async_with_config(request, Some(config), true),
    )
    .await;
    let (connection, response) = match result {
        Ok(Ok(value)) => value,
        error => {
            tracing::warn!(upstream = %upstream.address, path, ?error, "upstream WebSocket connection failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    if graphql
        && response
            .headers()
            .get("sec-websocket-protocol")
            .is_none_or(|value| value != "graphql-transport-ws")
    {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    let ws = if graphql {
        ws.protocols(["graphql-transport-ws"])
    } else {
        ws
    };
    ws.write_buffer_size(0)
        .max_write_buffer_size(limit + 1024)
        .max_message_size(if graphql { 65536 } else { 128 })
        .max_frame_size(if graphql { 65536 } else { 128 })
        .on_upgrade(move |browser| sockets::bridge(browser, connection, upstream.shutdown, path))
}

async fn recording_download(
    State(upstream): State<Upstream>,
    axum::extract::Path(id): axum::extract::Path<String>,
    request: axum::http::Request<Body>,
) -> Response {
    if uuid::Uuid::parse_str(&id).is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if *upstream.shutdown.borrow() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let mut forward = upstream.downloads.request(
        request.method().clone(),
        upstream
            .address
            .join(&format!("/recordings/{id}/download"))
            .unwrap(),
    );
    for name in [header::RANGE, header::IF_RANGE] {
        if let Some(value) = request.headers().get(&name) {
            forward = forward.header(name, value);
        }
    }
    let response = match forward.send().await {
        Ok(response) => response,
        Err(e) => {
            tracing::warn!(error=%e,"upstream recording download failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    let mut output = Response::builder().status(response.status());
    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_DISPOSITION,
        header::ACCEPT_RANGES,
        header::CONTENT_RANGE,
        header::LAST_MODIFIED,
        header::ETAG,
        header::CACHE_CONTROL,
    ] {
        if let Some(value) = response.headers().get(&name) {
            output = output.header(name, value);
        }
    }
    let mut shutdown = upstream.shutdown;
    let stream = response.bytes_stream().take_until(async move {
        let stopping = *shutdown.borrow();
        if !stopping {
            let _ = shutdown.changed().await;
        }
    });
    output.body(Body::from_stream(stream)).unwrap()
}
