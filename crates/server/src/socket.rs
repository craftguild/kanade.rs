use crate::session::{Radio, Session};
use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::{IntoResponse, Response},
};
use futures_util::SinkExt;
use kanade_protocol::Frame;
use serde::Deserialize;
use std::{
    collections::VecDeque,
    sync::{Arc, atomic::Ordering},
};
use tokio::{
    sync::broadcast::error::RecvError,
    time::{Duration, Instant, timeout},
};

pub async fn upgrade(State(radio): State<Radio>, ws: WebSocketUpgrade) -> Response {
    let Ok((id, session)) = radio.create_session() else {
        return axum::http::StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let shutdown = radio.shutdown.subscribe();
    ws.max_message_size(128)
        .max_frame_size(128)
        .on_upgrade(move |socket| async move {
            serve(socket, &id, session, shutdown).await;
            radio.release(id).await;
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ack {
    ack: String,
}

async fn serve(
    mut socket: WebSocket,
    id: &str,
    session: Arc<Session>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) {
    let mut iq = session.iq.subscribe();
    let hello = serde_json::json!({ "streamId": id, "protocol": 1 });
    if socket
        .send(Message::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        return;
    }
    let mut outstanding = VecDeque::new();
    let mut last_ack = Instant::now();
    let mut timer = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    let Ok(ack) = serde_json::from_str::<Ack>(&text) else { break };
                    let Ok(sequence) = ack.ack.parse::<u64>() else { break };
                    if outstanding.contains(&sequence) {
                        while outstanding.front().is_some_and(|front| *front <= sequence) { outstanding.pop_front(); }
                        last_ack = Instant::now();
                    }
                }
                Some(Ok(Message::Ping(payload))) => { if socket.send(Message::Pong(payload)).await.is_err() { break; } }
                Some(Ok(Message::Pong(_))) => {}
                _ => break,
            },
            block = iq.recv(), if outstanding.len() < 8 => match block {
                Ok(bytes) => {
                    let Ok(frame) = Frame::parse(&bytes) else { break };
                    if outstanding.is_empty() { last_ack = Instant::now(); }
                    outstanding.push_back(frame.header.sequence);
                    let message = Message::Binary(bytes.as_ref().clone().into());
                    if !matches!(timeout(Duration::from_secs(5), socket.send(message)).await, Ok(Ok(()))) { break; }
                }
                Err(RecvError::Lagged(count)) => { session.dropped.fetch_add(count, Ordering::Relaxed); }
                Err(RecvError::Closed) => break,
            },
            _ = timer.tick() => {
                if !outstanding.is_empty() && last_ack.elapsed() > Duration::from_secs(15) { break; }
            }
        }
    }
    let _ = socket.close().await;
}
