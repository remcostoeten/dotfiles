use crate::DaemonState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query as AxumQuery, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use todo_protocol::{
    Event, PROTOCOL_VERSION, RequestEnvelope, RequestKind, ResponseEnvelope, ServerMessage,
};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

#[derive(Clone)]
pub struct HttpState {
    pub daemon: Arc<DaemonState>,
    pub token: Arc<str>,
}

#[derive(Debug, Deserialize)]
struct WsAuthQuery {
    token: Option<String>,
}

/// Resolve an explicit bearer token or load/generate a persistent local 256-bit hex token.
pub fn resolve_or_create_token(
    explicit: Option<String>,
    token_path: &Path,
) -> std::io::Result<String> {
    if let Some(tok) = explicit {
        let trimmed = tok.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }

    if let Ok(existing) = std::fs::read_to_string(token_path) {
        let trimmed = existing.trim();
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }

    if let Some(parent) = token_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let generated = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    std::fs::write(token_path, format!("{generated}\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(token_path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(generated)
}

pub async fn bind_http(addr: &str) -> std::io::Result<(TcpListener, SocketAddr)> {
    let listener = TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    Ok((listener, local))
}

pub fn build_router(
    daemon: Arc<DaemonState>,
    token: String,
    static_dir: Option<PathBuf>,
) -> Router {
    let state = HttpState {
        daemon,
        token: Arc::from(token),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    let mut router = Router::new()
        .route("/health", get(health_handler))
        .route("/rpc", post(rpc_handler))
        .route("/ws", get(ws_handler))
        .with_state(state)
        .layer(cors);

    if let Some(dir) = static_dir {
        let index = dir.join("index.html");
        let serve = ServeDir::new(&dir).fallback(ServeFile::new(index));
        router = router.fallback_service(serve);
    }

    router
}

fn tokens_match(provided: &str, expected: &str) -> bool {
    let a = provided.as_bytes();
    let b = expected.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_bearer<'a>(headers: &'a HeaderMap, query_token: Option<&'a str>) -> Option<&'a str> {
    if let Some(val) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        let trimmed = val.trim();
        if let Some(rest) = trimmed.strip_prefix("Bearer ").or_else(|| trimmed.strip_prefix("bearer ")) {
            return Some(rest.trim());
        }
    }
    query_token.map(str::trim).filter(|s| !s.is_empty())
}

fn unauthorized_response() -> Response {
    let body = Json(ResponseEnvelope::err(
        0,
        "unauthorized",
        "missing or invalid bearer token",
    ));
    let mut resp = (StatusCode::UNAUTHORIZED, body).into_response();
    resp.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        HeaderValue::from_static("Bearer"),
    );
    resp
}

async fn health_handler() -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "protocol_version": PROTOCOL_VERSION,
    }))
}

async fn rpc_handler(
    State(state): State<HttpState>,
    headers: HeaderMap,
    body: String,
) -> Response {
    match extract_bearer(&headers, None) {
        Some(tok) if tokens_match(tok, &state.token) => {}
        _ => return unauthorized_response(),
    }

    let req: RequestEnvelope = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ResponseEnvelope::err(
                    0,
                    "invalid_json",
                    format!("malformed request: {err}"),
                )),
            )
                .into_response();
        }
    };

    let resp = state.daemon.handle_request(req);
    (StatusCode::OK, Json(resp)).into_response()
}

async fn ws_handler(
    State(state): State<HttpState>,
    headers: HeaderMap,
    AxumQuery(query): AxumQuery<WsAuthQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    match extract_bearer(&headers, query.token.as_deref()) {
        Some(tok) if tokens_match(tok, &state.token) => {}
        _ => return unauthorized_response(),
    }

    let daemon = Arc::clone(&state.daemon);
    ws.on_upgrade(move |socket| handle_ws_socket(socket, daemon))
}

async fn handle_ws_socket(socket: WebSocket, state: Arc<DaemonState>) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let mut event_rx: Option<broadcast::Receiver<Event>> = None;

    loop {
        if let Some(rx) = event_rx.as_mut() {
            tokio::select! {
                incoming = ws_rx.next() => {
                    match incoming {
                        Some(Ok(Message::Text(text))) => {
                            if !process_ws_text(&text, &state, &mut ws_tx, &mut event_rx).await {
                                break;
                            }
                        }
                        Some(Ok(Message::Ping(payload))) => {
                            if ws_tx.send(Message::Pong(payload)).await.is_err() {
                                break;
                            }
                        }
                        Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                        Some(Ok(_)) => {}
                    }
                }
                ev = rx.recv() => {
                    match ev {
                        Ok(payload) => {
                            let msg = ServerMessage::Event { payload };
                            let Ok(json) = serde_json::to_string(&msg) else {
                                continue;
                            };
                            if ws_tx.send(Message::Text(json.into())).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        } else {
            match ws_rx.next().await {
                Some(Ok(Message::Text(text))) => {
                    if !process_ws_text(&text, &state, &mut ws_tx, &mut event_rx).await {
                        break;
                    }
                }
                Some(Ok(Message::Ping(payload))) => {
                    if ws_tx.send(Message::Pong(payload)).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            }
        }
    }
}

async fn process_ws_text<S>(
    text: &str,
    state: &Arc<DaemonState>,
    ws_tx: &mut S,
    event_rx: &mut Option<broadcast::Receiver<Event>>,
) -> bool
where
    S: futures_util::Sink<Message> + Unpin,
{
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }

    let req: RequestEnvelope = match serde_json::from_str(trimmed) {
        Ok(r) => r,
        Err(err) => {
            let msg = ServerMessage::Response(ResponseEnvelope::err(
                0,
                "invalid_json",
                format!("malformed request: {err}"),
            ));
            let Ok(json) = serde_json::to_string(&msg) else {
                return false;
            };
            return ws_tx.send(Message::Text(json.into())).await.is_ok();
        }
    };

    if matches!(req.kind, RequestKind::Subscribe) && event_rx.is_none() {
        *event_rx = Some(state.events_tx.subscribe());
    }

    let resp = ServerMessage::Response(state.handle_request(req));
    let Ok(json) = serde_json::to_string(&resp) else {
        return false;
    };
    ws_tx.send(Message::Text(json.into())).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::NotificationManager;
    use std::sync::Mutex;
    use std::time::Instant;
    use todo_core::Core;
    use todo_ipc::IpcEndpoint;
    use todo_protocol::{Command, Lane, Priority, Query, QueryResult, ResponsePayload};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::{Notify, mpsc};
    use tokio_tungstenite::tungstenite::Message as WsMsg;

    async fn spawn_test_http(static_dir: Option<PathBuf>) -> (SocketAddr, String, Arc<DaemonState>) {
        let core = Core::open_in_memory(Arc::new(todo_core::clock::SystemClock))
            .expect("in-memory core");
        let (events_tx, _) = broadcast::channel::<Event>(32);
        let (action_tx, _action_rx) = mpsc::unbounded_channel();
        let notifier = Arc::new(NotificationManager::new(action_tx).await);
        let state = Arc::new(DaemonState {
            core: Mutex::new(core),
            events_tx,
            scheduler_rearm: Arc::new(Notify::new()),
            notifier,
            started_at: Instant::now(),
            db_path: PathBuf::from(":memory:"),
            endpoint: IpcEndpoint::from_raw("/tmp/test-todod.sock"),
            http_url: None,
        });

        let token = "test-secret-token-123".to_string();
        let app = build_router(Arc::clone(&state), token.clone(), static_dir);
        let (listener, addr) = bind_http("127.0.0.1:0").await.expect("bind");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (addr, token, state)
    }

    async fn raw_http_request(addr: SocketAddr, request: &str) -> String {
        let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
        stream.write_all(request.as_bytes()).await.expect("write");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn rpc_enforces_bearer_auth_and_executes_protocol() {
        let (addr, token, _) = spawn_test_http(None).await;

        let ping = serde_json::to_string(&RequestEnvelope::query(1, Query::Ping)).unwrap();
        let unauth_req = format!(
            "POST /rpc HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            ping.len(),
            ping
        );
        let unauth_resp = raw_http_request(addr, &unauth_req).await;
        assert!(unauth_resp.starts_with("HTTP/1.1 401"), "got: {unauth_resp}");

        let auth_req = format!(
            "POST /rpc HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            ping.len(),
            ping
        );
        let auth_resp = raw_http_request(addr, &auth_req).await;
        assert!(auth_resp.starts_with("HTTP/1.1 200"), "got: {auth_resp}");
        let body = auth_resp.split("\r\n\r\n").nth(1).unwrap();
        let env: ResponseEnvelope = serde_json::from_str(body).expect("parse envelope");
        assert!(env.ok);
        assert!(matches!(
            env.result,
            Some(ResponsePayload::Query(QueryResult::Pong { protocol_version: 1 }))
        ));
    }

    #[tokio::test]
    async fn ws_subscribes_and_receives_live_state_changed_from_rpc() {
        let (addr, token, _) = spawn_test_http(None).await;

        let ws_url = format!("ws://{addr}/ws?token={token}");
        let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url)
            .await
            .expect("ws connect");

        let sub = serde_json::to_string(&RequestEnvelope::subscribe(7)).unwrap();
        ws.send(WsMsg::Text(sub.into())).await.expect("send sub");

        let first = ws.next().await.expect("sub frame").expect("ws ok");
        let WsMsg::Text(text) = first else {
            panic!("expected text frame");
        };
        let msg: ServerMessage = serde_json::from_str(&text).expect("parse ServerMessage");
        assert!(matches!(
            msg,
            ServerMessage::Response(ResponseEnvelope {
                id: 7,
                ok: true,
                result: Some(ResponsePayload::Subscribed { .. }),
                ..
            })
        ));

        // Mutate state via POST /rpc and verify WS receives live Event::StateChanged
        let create = serde_json::to_string(&RequestEnvelope::command(
            8,
            Command::TaskCreate {
                text: "Ship HTTP + WS".into(),
                parent: None,
                is_epic: false,
                priority: Priority::High,
                due: None,
                repeat: None,
                board: None,
                lane: Lane::Now,
                off_board: false,
                sound: None,
                on_fire: None,
            },
        ))
        .unwrap();
        let req = format!(
            "POST /rpc HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            create.len(),
            create
        );
        let resp = raw_http_request(addr, &req).await;
        assert!(resp.starts_with("HTTP/1.1 200"), "got: {resp}");

        let second = tokio::time::timeout(std::time::Duration::from_secs(2), ws.next())
            .await
            .expect("event timeout")
            .expect("event frame")
            .expect("ws ok");
        let WsMsg::Text(ev_text) = second else {
            panic!("expected event text frame");
        };
        let ev_msg: ServerMessage = serde_json::from_str(&ev_text).expect("parse event");
        match ev_msg {
            ServerMessage::Event {
                payload: Event::StateChanged { summary, .. },
            } => {
                assert_eq!(summary.pending_count, 1);
                assert_eq!(summary.now_tasks[0].text, "Ship HTTP + WS");
            }
            other => panic!("unexpected ws message: {other:?}"),
        }
    }

    #[tokio::test]
    async fn static_dir_serves_spa_index_without_blocking_health() {
        let dir = std::env::temp_dir().join(format!("todo-v2-static-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<!doctype html><title>todo-v2</title>").unwrap();

        let (addr, _, _) = spawn_test_http(Some(dir.clone())).await;

        let idx = raw_http_request(
            addr,
            "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(idx.starts_with("HTTP/1.1 200"), "got: {idx}");
        assert!(idx.contains("<title>todo-v2</title>"));

        let health = raw_http_request(
            addr,
            "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(health.contains("\"protocol_version\":1"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
