mod paths;
mod platform;

use chrono::Utc;
use clap::Parser;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use todo_core::Core;
use todo_protocol::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Notify, broadcast};

#[derive(Debug, Parser)]
#[command(name = "todod", about = "todo v2 background daemon")]
struct Args {
    /// Override SQLite database path
    #[arg(long)]
    db: Option<PathBuf>,

    /// Override IPC Unix socket path
    #[arg(long)]
    socket: Option<PathBuf>,
}

struct DaemonState {
    core: Mutex<Core>,
    events_tx: broadcast::Sender<Event>,
    scheduler_rearm: Notify,
    started_at: Instant,
    db_path: PathBuf,
    socket_path: PathBuf,
}

impl DaemonState {
    fn handle_request(&self, req: RequestEnvelope) -> ResponseEnvelope {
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
            RequestKind::Command { payload } => {
                let outcome = {
                    let mut core = self.core.lock().expect("core mutex");
                    core.execute(payload)
                };
                match outcome {
                    Ok(out) => {
                        self.scheduler_rearm.notify_one();
                        for ev in out.events {
                            let _ = self.events_tx.send(ev);
                        }
                        ResponseEnvelope::ok(req.id, ResponsePayload::Command(out.result))
                    }
                    Err(err) => ResponseEnvelope::err(req.id, err.code(), err.to_string()),
                }
            }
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
                        socket_path: self.socket_path.display().to_string(),
                        uptime_secs: self.started_at.elapsed().as_secs(),
                        seq,
                        next_wakeup_at,
                    };
                    ResponseEnvelope::ok(req.id, ResponsePayload::Query(QueryResult::DaemonInfo(info)))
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
                    Ok(s) => ResponseEnvelope::ok(req.id, ResponsePayload::Subscribed { summary: s }),
                    Err(err) => ResponseEnvelope::err(req.id, err.code(), err.to_string()),
                }
            }
        }
    }
}

#[cfg(unix)]
#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("[todod] fatal: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(unix))]
fn main() {
    eprintln!("[todod] Windows Named Pipe transport not yet implemented in this slice");
    std::process::exit(1);
}

#[cfg(unix)]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    use tokio::net::UnixListener;

    let args = Args::parse();
    let db_path = args.db.unwrap_or_else(paths::db_path);
    let socket_path = args.socket.unwrap_or_else(paths::socket_path);

    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Check if another daemon is already active on this socket.
    if socket_path.exists() {
        if tokio::net::UnixStream::connect(&socket_path).await.is_ok() {
            eprintln!("[todod] already running on {}", socket_path.display());
            return Ok(());
        }
        let _ = std::fs::remove_file(&socket_path);
    }

    let core = Core::open(&db_path)?;
    let listener = UnixListener::bind(&socket_path)?;
    std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600))?;

    let (events_tx, _) = broadcast::channel::<Event>(128);
    let state = Arc::new(DaemonState {
        core: Mutex::new(core),
        events_tx,
        scheduler_rearm: Notify::new(),
        started_at: Instant::now(),
        db_path: db_path.clone(),
        socket_path: socket_path.clone(),
    });

    // Spawn sleep-efficient scheduler loop.
    let sched_state = Arc::clone(&state);
    tokio::spawn(async move {
        scheduler_loop(sched_state).await;
    });

    eprintln!(
        "[todod] listening on {} (db: {})",
        socket_path.display(),
        db_path.display()
    );

    let mut sigterm =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _)) => {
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
            _ = tokio::signal::ctrl_c() => {
                eprintln!("[todod] shutting down (SIGINT)");
                break;
            }
            _ = sigterm.recv() => {
                eprintln!("[todod] shutting down (SIGTERM)");
                break;
            }
        }
    }

    let _ = std::fs::remove_file(&socket_path);
    Ok(())
}

#[cfg(unix)]
async fn handle_client(stream: tokio::net::UnixStream, state: Arc<DaemonState>) {
    let (read_half, mut write_half) = stream.into_split();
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

async fn process_line<W: AsyncWriteExt + Unpin>(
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

async fn write_ndjson<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    msg: &ServerMessage,
) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(msg).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    writer.write_all(&bytes).await?;
    writer.flush().await
}

/// Sleeps until the exact next alarm/focus trigger — zero polling.
async fn scheduler_loop(state: Arc<DaemonState>) {
    loop {
        // 1. Fire anything already due.
        let due_outcome = {
            let mut core = state.core.lock().expect("core mutex");
            core.process_due()
        };

        if let Ok(outcome) = due_outcome {
            for alarm in outcome.triggered_alarms {
                let title = match alarm.kind {
                    AlarmKind::Timer => "Timer done",
                    AlarmKind::Alarm => "Alarm",
                    AlarmKind::Reminder => "Task reminder",
                };
                platform::send_notification(title, &alarm.label).await;
                if let Some(hook) = alarm.on_fire {
                    platform::spawn_hook(hook);
                }
            }
            for focus in outcome.ended_focus {
                platform::send_notification("Focus session ended", &focus.name).await;
            }
            for ev in outcome.events {
                let _ = state.events_tx.send(ev);
            }
        }

        // 2. Sleep until exact next wakeup or until a mutation rearms the scheduler.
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
