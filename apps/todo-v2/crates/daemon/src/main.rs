mod http;
mod platform;

use crate::platform::{NotificationManager, NotificationRequest, NotificationTarget};
use chrono::Utc;
use clap::Parser;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use todo_core::Core;
use todo_ipc::{AsyncIpcListener, AsyncIpcStream, IpcEndpoint, write_ndjson};
use todo_protocol::*;
use tokio::io::{AsyncBufReadExt, AsyncWrite, BufReader};
use tokio::sync::{Notify, broadcast, mpsc};

#[derive(Debug, Parser)]
#[command(name = "todod", about = "todo v2 background daemon")]
struct Args {
    /// Override SQLite database path
    #[arg(long)]
    db: Option<PathBuf>,

    /// Override IPC socket / Named Pipe endpoint
    #[arg(long)]
    socket: Option<String>,

    /// Opt-in HTTP + WebSocket listener address (defaults to 127.0.0.1:4193 when flag is passed without value)
    #[arg(
        long,
        env = "TODO_V2_HTTP_ADDR",
        num_args = 0..=1,
        default_missing_value = "127.0.0.1:4193"
    )]
    http: Option<String>,

    /// Explicit bearer token for HTTP/WS transport (defaults to auto-generated local token)
    #[arg(long, env = "TODO_V2_HTTP_TOKEN")]
    http_token: Option<String>,

    /// Optional built static Web UI directory served on `/` in self-hosted mode
    #[arg(long, env = "TODO_V2_STATIC_DIR")]
    static_dir: Option<PathBuf>,
}

pub(crate) struct DaemonState {
    pub(crate) core: Mutex<Core>,
    pub(crate) events_tx: broadcast::Sender<Event>,
    pub(crate) scheduler_rearm: Arc<Notify>,
    pub(crate) notifier: Arc<NotificationManager>,
    pub(crate) started_at: Instant,
    pub(crate) db_path: PathBuf,
    pub(crate) endpoint: IpcEndpoint,
    pub(crate) http_url: Option<String>,
}

impl DaemonState {
    pub(crate) fn execute_command(
        &self,
        cmd: Command,
    ) -> Result<CommandResult, todo_core::error::CoreError> {
        let outcome = {
            let mut core = self.core.lock().expect("core mutex");
            core.execute(cmd)?
        };
        self.scheduler_rearm.notify_one();
        for ev in outcome.events {
            let _ = self.events_tx.send(ev);
        }
        Ok(outcome.result)
    }

    pub(crate) fn handle_request(&self, req: RequestEnvelope) -> ResponseEnvelope {
        if req.v != PROTOCOL_VERSION {
            return ResponseEnvelope::err(
                req.id,
                "protocol_mismatch",
                format!(
                    "unsupported protocol version {} (daemon expects {})",
                    req.v, PROTOCOL_VERSION
                ),
            );
        }

        match req.kind {
            RequestKind::Command { payload } => match self.execute_command(payload) {
                Ok(result) => ResponseEnvelope::ok(req.id, ResponsePayload::Command(result)),
                Err(err) => ResponseEnvelope::err(req.id, err.code(), err.to_string()),
            },
            RequestKind::Query { payload } => match payload {
                Query::DaemonInfo => {
                    let (seq, next_wakeup_at) = {
                        let core = self.core.lock().expect("core mutex");
                        (
                            core.current_seq().unwrap_or(0),
                            core.next_wakeup_at().ok().flatten(),
                        )
                    };
                    let info = DaemonInfo {
                        protocol_version: PROTOCOL_VERSION,
                        pid: std::process::id(),
                        db_path: self.db_path.display().to_string(),
                        socket_path: self.endpoint.to_string(),
                        http_url: self.http_url.clone(),
                        uptime_secs: self.started_at.elapsed().as_secs(),
                        seq,
                        next_wakeup_at,
                    };
                    ResponseEnvelope::ok(
                        req.id,
                        ResponsePayload::Query(QueryResult::DaemonInfo(info)),
                    )
                }
                other => {
                    let res = {
                        let core = self.core.lock().expect("core mutex");
                        core.query(other)
                    };
                    match res {
                        Ok(q) => ResponseEnvelope::ok(req.id, ResponsePayload::Query(q)),
                        Err(err) => ResponseEnvelope::err(req.id, err.code(), err.to_string()),
                    }
                }
            },
            RequestKind::Subscribe => {
                let summary = {
                    let core = self.core.lock().expect("core mutex");
                    core.status_summary()
                };
                match summary {
                    Ok(s) => {
                        ResponseEnvelope::ok(req.id, ResponsePayload::Subscribed { summary: s })
                    }
                    Err(err) => ResponseEnvelope::err(req.id, err.code(), err.to_string()),
                }
            }
        }
    }
}

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("[todod] fatal: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let db_path = args.db.unwrap_or_else(todo_ipc::db_path);
    let endpoint = args
        .socket
        .map(IpcEndpoint::from_raw)
        .unwrap_or_else(todo_ipc::default_endpoint);

    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut listener = match AsyncIpcListener::bind(endpoint.clone()).await {
        Ok(l) => l,
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
            eprintln!("[todod] already running on {endpoint}");
            return Ok(());
        }
        Err(err) => return Err(err.into()),
    };

    // Opt-in HTTP + WebSocket binding (disabled unless --http / TODO_V2_HTTP_ADDR is set).
    let http_binding = if let Some(addr) = args.http.as_deref() {
        let token_path = todo_ipc::http_token_path();
        let token = http::resolve_or_create_token(args.http_token.clone(), &token_path)?;
        let (tcp_listener, local_addr) = http::bind_http(addr).await?;
        let url = format!("http://{local_addr}");
        let addr_path = todo_ipc::http_addr_path();
        if let Some(parent) = addr_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&addr_path, format!("{url}\n"));
        Some((tcp_listener, url, token, token_path, addr_path))
    } else {
        None
    };

    let core = Core::open(&db_path)?;
    let (events_tx, _) = broadcast::channel::<Event>(128);
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<Command>();
    let notifier = Arc::new(NotificationManager::new(action_tx).await);

    let state = Arc::new(DaemonState {
        core: Mutex::new(core),
        events_tx,
        scheduler_rearm: Arc::new(Notify::new()),
        notifier,
        started_at: Instant::now(),
        db_path: db_path.clone(),
        endpoint: listener.endpoint().clone(),
        http_url: http_binding.as_ref().map(|(_, url, _, _, _)| url.clone()),
    });

    // Apply interactive desktop notification button clicks directly to core state.
    let action_state = Arc::clone(&state);
    tokio::spawn(async move {
        while let Some(cmd) = action_rx.recv().await {
            if let Err(err) = action_state.execute_command(cmd) {
                eprintln!("[todod] notification action failed: {err}");
            }
        }
    });

    // Monitor OS suspend/resume & clock/timezone jumps to recover missed alarms immediately.
    platform::spawn_wake_monitor(Arc::clone(&state.scheduler_rearm));

    // Spawn sleep-efficient scheduler loop.
    let sched_state = Arc::clone(&state);
    tokio::spawn(async move {
        scheduler_loop(sched_state).await;
    });

    let mut http_addr_cleanup: Option<PathBuf> = None;
    if let Some((tcp_listener, url, token, token_path, addr_path)) = http_binding {
        let router = http::build_router(Arc::clone(&state), token, args.static_dir.clone());
        eprintln!(
            "[todod] http/ws listening on {url} (token: {})",
            token_path.display()
        );
        http_addr_cleanup = Some(addr_path);
        tokio::spawn(async move {
            if let Err(err) = axum::serve(tcp_listener, router).await {
                eprintln!("[todod] http server error: {err}");
            }
        });
    }

    eprintln!(
        "[todod] listening on {} (db: {})",
        listener.endpoint(),
        db_path.display()
    );

    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                match accepted {
                    Ok(stream) => {
                        let st = Arc::clone(&state);
                        tokio::spawn(async move {
                            handle_client(stream, st).await;
                        });
                    }
                    Err(err) => {
                        eprintln!("[todod] accept error: {err}");
                    }
                }
            }
            _ = &mut shutdown => {
                eprintln!("[todod] shutting down");
                break;
            }
        }
    }

    if let Some(addr_path) = http_addr_cleanup {
        let _ = std::fs::remove_file(addr_path);
    }

    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut sigterm =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
    }

    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

async fn handle_client(stream: AsyncIpcStream, state: Arc<DaemonState>) {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    let mut event_rx: Option<broadcast::Receiver<Event>> = None;

    loop {
        line.clear();
        if let Some(rx) = event_rx.as_mut() {
            tokio::select! {
                read_res = reader.read_line(&mut line) => {
                    match read_res {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            if !process_line(&line, &state, &mut write_half, &mut event_rx).await {
                                break;
                            }
                        }
                    }
                }
                ev = rx.recv() => {
                    match ev {
                        Ok(payload) => {
                            let msg = ServerMessage::Event { payload };
                            if write_ndjson(&mut write_half, &msg).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        } else {
            match reader.read_line(&mut line).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if !process_line(&line, &state, &mut write_half, &mut event_rx).await {
                        break;
                    }
                }
            }
        }
    }
}

async fn process_line<W: AsyncWrite + Unpin>(
    line: &str,
    state: &Arc<DaemonState>,
    writer: &mut W,
    event_rx: &mut Option<broadcast::Receiver<Event>>,
) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return true;
    }

    let req: RequestEnvelope = match serde_json::from_str(trimmed) {
        Ok(r) => r,
        Err(err) => {
            let resp = ServerMessage::Response(ResponseEnvelope::err(
                0,
                "invalid_json",
                format!("malformed request: {err}"),
            ));
            return write_ndjson(writer, &resp).await.is_ok();
        }
    };

    let wants_subscribe = matches!(req.kind, RequestKind::Subscribe);
    if wants_subscribe && event_rx.is_none() {
        *event_rx = Some(state.events_tx.subscribe());
    }

    let resp = ServerMessage::Response(state.handle_request(req));
    write_ndjson(writer, &resp).await.is_ok()
}

/// Sleeps until the exact next alarm/focus trigger — zero polling.
async fn scheduler_loop(state: Arc<DaemonState>) {
    loop {
        let due_outcome = {
            let mut core = state.core.lock().expect("core mutex");
            core.process_due()
        };

        if let Ok(outcome) = due_outcome {
            for ev in outcome.events {
                let _ = state.events_tx.send(ev);
            }
            for alarm in outcome.triggered_alarms {
                let title = match alarm.kind {
                    AlarmKind::Timer => "Timer done",
                    AlarmKind::Alarm => "Alarm",
                    AlarmKind::Reminder => "Task reminder",
                };
                platform::play_alert_sound(alarm.sound.as_deref());
                if let Some(hook) = alarm.on_fire {
                    platform::spawn_hook(hook);
                }
                state
                    .notifier
                    .send(NotificationRequest {
                        title: title.to_string(),
                        body: alarm.label,
                        target: NotificationTarget::Alarm {
                            alarm_id: alarm.id,
                            task_id: alarm.task_id,
                        },
                    })
                    .await;
            }
            for focus in outcome.ended_focus {
                platform::play_alert_sound(None);
                state
                    .notifier
                    .send(NotificationRequest {
                        title: "Focus session ended".to_string(),
                        body: focus.name,
                        target: NotificationTarget::FocusEnded,
                    })
                    .await;
            }
        }

        let next = {
            let core = state.core.lock().expect("core mutex");
            core.next_wakeup_at().ok().flatten()
        };

        match next {
            Some(at) => {
                let delta = (at - Utc::now()).to_std().unwrap_or(Duration::ZERO);
                if delta.is_zero() {
                    continue;
                }
                tokio::select! {
                    _ = tokio::time::sleep(delta) => {}
                    _ = state.scheduler_rearm.notified() => {}
                }
            }
            None => {
                state.scheduler_rearm.notified().await;
            }
        }
    }
}
