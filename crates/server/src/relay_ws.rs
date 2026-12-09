use axum::extract::ws::{CloseFrame, Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::{net::TcpStream, sync::watch, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Message as Remote, protocol::CloseFrame as RemoteClose},
};

pub(super) async fn bridge(
    browser: WebSocket,
    upstream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    mut shutdown: watch::Receiver<bool>,
    path: &'static str,
) {
    if *shutdown.borrow() {
        return;
    }
    let (mut browser_write, mut browser_read) = browser.split();
    let (mut upstream_write, mut upstream_read) = upstream.split();
    let to_upstream = async {
        while let Some(message) = browser_read.next().await {
            let message = message.map_err(|error| error.to_string())?;
            let close = matches!(message, Message::Close(_));
            timeout(
                Duration::from_secs(5),
                upstream_write.send(to_remote(message)),
            )
            .await
            .map_err(|_| "Upstream send timed out".to_owned())?
            .map_err(|error| error.to_string())?;
            if close {
                break;
            }
        }
        Ok::<_, String>(())
    };
    let to_browser = async {
        while let Some(message) = upstream_read.next().await {
            let message = message.map_err(|error| error.to_string())?;
            let close = matches!(message, Remote::Close(_));
            let Some(message) = to_browser(message) else {
                continue;
            };
            timeout(Duration::from_secs(5), browser_write.send(message))
                .await
                .map_err(|_| "Downstream send timed out".to_owned())?
                .map_err(|error| error.to_string())?;
            if close {
                break;
            }
        }
        Ok::<_, String>(())
    };
    tracing::debug!(path, "upstream relay opened");
    let result = tokio::select! {
        biased;
        _ = shutdown.changed() => Ok(()),
        result = to_upstream => result,
        result = to_browser => result,
    };
    tracing::debug!(path, ?result, "upstream relay closed");
}

fn to_remote(message: Message) -> Remote {
    match message {
        Message::Text(value) => Remote::Text(value.as_str().into()),
        Message::Binary(value) => Remote::Binary(value),
        Message::Ping(value) => Remote::Ping(value),
        Message::Pong(value) => Remote::Pong(value),
        Message::Close(value) => Remote::Close(value.map(|value| RemoteClose {
            code: value.code.into(),
            reason: value.reason.as_str().into(),
        })),
    }
}
fn to_browser(message: Remote) -> Option<Message> {
    Some(match message {
        Remote::Text(value) => Message::Text(value.as_str().into()),
        Remote::Binary(value) => Message::Binary(value),
        Remote::Ping(value) => Message::Ping(value),
        Remote::Pong(value) => Message::Pong(value),
        Remote::Close(value) => Message::Close(value.map(|value| CloseFrame {
            code: value.code.into(),
            reason: value.reason.as_str().into(),
        })),
        Remote::Frame(_) => return None,
    })
}
