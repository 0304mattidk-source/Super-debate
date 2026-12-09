use axum::{extract::{State, ws::{Message, WebSocket, WebSocketUpgrade}}, http::HeaderMap, response::Response};
use futures_util::{SinkExt, StreamExt};
use crate::{auth, error::ApiError, state::AppState};

pub async fn events(
    State(state): State<AppState>,
    headers: HeaderMap,
    websocket: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let username = auth::authenticate(&state, &headers).await?;
    Ok(websocket.on_upgrade(move |socket| run_socket(socket, state, username)))
}

async fn run_socket(socket: WebSocket, state: AppState, username: String) {
    let mut events = state.hub.subscribe(&username).await;
    let (mut sender, mut receiver) = socket.split();

    loop {
        tokio::select! {
            event = events.recv() => {
                match event {
                    Ok(event) => {
                        let Ok(json) = serde_json::to_string(&event) else { continue; };
                        if sender.send(Message::Text(json.into())).await.is_err() { break; }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        let _ = sender.send(Message::Text(r#"{"type":"refresh"}"#.to_owned().into())).await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() { break; }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(error)) => {
                        tracing::debug!(user = %username, error = %error, "WebSocket closed");
                        break;
                    }
                }
            }
        }
    }
}
