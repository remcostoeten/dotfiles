use crate::model::{TrayCommand, TraySnapshot};
use std::path::PathBuf;
use std::time::Duration;
use todo_protocol::*;
use tokio::sync::{mpsc, watch};

pub fn default_socket_path() -> PathBuf {
    if let Ok(custom) = std::env::var("TODO_V2_SOCKET") {
        return PathBuf::from(custom);
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
            if !runtime.is_empty() {
                return PathBuf::from(runtime).join("todo-v2").join("todod.sock");
            }
        }
    }

    std::env::temp_dir().join("todo-v2").join("todod.sock")
}

/// Runs the persistent connection to `todod` with automatic reconnect.
/// Publishes live `TraySnapshot` updates on `state_tx` and forwards menu clicks from `cmd_rx`.
#[cfg(unix)]
pub async fn run_ipc_loop(
    socket_path: PathBuf,
    state_tx: watch::Sender<TraySnapshot>,
    mut cmd_rx: mpsc::UnboundedReceiver<TrayCommand>,
) {
    use tokio::io::{AsyncBufReadExt, BufReader};
    use tokio::net::UnixStream;

    let mut next_id: u64 = 1;
    let mut backoff = Duration::from_millis(250);

    loop {
        match UnixStream::connect(&socket_path).await {
            Ok(stream) => {
                backoff = Duration::from_millis(250);
                let (read_half, mut write_half) = stream.into_split();
                let mut reader = BufReader::new(read_half);

                // Subscribe to live state + events
                let sub_req = RequestEnvelope::subscribe(next_id);
                next_id += 1;
                if write_req(&mut write_half, &sub_req).await.is_err() {
                    mark_disconnected(&state_tx);
                    tokio::time::sleep(backoff).await;
                    continue;
                }

                let mut line = String::new();
                loop {
                    line.clear();
                    tokio::select! {
                        read_res = reader.read_line(&mut line) => {
                            match read_res {
                                Ok(0) | Err(_) => {
                                    mark_disconnected(&state_tx);
                                    break;
                                }
                                Ok(_) => {
                                    handle_server_line(&line, &state_tx);
                                }
                            }
                        }
                        maybe_cmd = cmd_rx.recv() => {
                            let Some(cmd) = maybe_cmd else {
                                return; // Tray is shutting down
                            };
                            let req = RequestEnvelope::command(next_id, cmd.into_protocol());
                            next_id += 1;
                            if write_req(&mut write_half, &req).await.is_err() {
                                mark_disconnected(&state_tx);
                                break;
                            }
                        }
                    }
                }
            }
            Err(_) => {
                mark_disconnected(&state_tx);
                // Drain queued clicks while offline rather than piling up stale actions
                while cmd_rx.try_recv().is_ok() {}
            }
        }

        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(3));
    }
}

#[cfg(not(unix))]
pub async fn run_ipc_loop(
    _socket_path: PathBuf,
    state_tx: watch::Sender<TraySnapshot>,
    mut cmd_rx: mpsc::UnboundedReceiver<TrayCommand>,
) {
    // Windows Named Pipe transport (`\\.\pipe\todo-v2`) will plug directly in here once
    // `todod` gains its Windows Named Pipe listener.
    mark_disconnected(&state_tx);
    while cmd_rx.recv().await.is_some() {}
}

#[cfg(unix)]
async fn write_req<W: tokio::io::AsyncWriteExt + Unpin>(
    writer: &mut W,
    req: &RequestEnvelope,
) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(req).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    writer.write_all(&bytes).await?;
    writer.flush().await
}

fn handle_server_line(line: &str, state_tx: &watch::Sender<TraySnapshot>) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(msg) = serde_json::from_str::<ServerMessage>(trimmed) else {
        return;
    };

    match msg {
        ServerMessage::Response(resp) => {
            if let Some(ResponsePayload::Subscribed { summary }) = resp.result {
                let _ = state_tx.send(TraySnapshot {
                    connected: true,
                    summary: Some(summary),
                });
            }
        }
        ServerMessage::Event { payload } => {
            if let Event::StateChanged { summary, .. } = payload {
                let _ = state_tx.send(TraySnapshot {
                    connected: true,
                    summary: Some(summary),
                });
            }
        }
    }
}

fn mark_disconnected(state_tx: &watch::Sender<TraySnapshot>) {
    state_tx.send_modify(|snap| {
        snap.connected = false;
    });
}
