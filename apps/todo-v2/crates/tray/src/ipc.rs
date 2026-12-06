use crate::model::{TrayCommand, TraySnapshot};
use std::time::Duration;
use todo_ipc::{IpcEndpoint, connect_async, write_ndjson};
use todo_protocol::*;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{mpsc, watch};

/// Runs the persistent cross-OS connection to `todod` (Unix socket or Windows Named Pipe)
/// with exponential-backoff auto-reconnect.
pub async fn run_ipc_loop(
    endpoint: IpcEndpoint,
    state_tx: watch::Sender<TraySnapshot>,
    mut cmd_rx: mpsc::UnboundedReceiver<TrayCommand>,
) {
    let mut next_id: u64 = 1;
    let mut backoff = Duration::from_millis(250);

    loop {
        match connect_async(&endpoint).await {
            Ok(stream) => {
                backoff = Duration::from_millis(250);
                let (read_half, mut write_half) = tokio::io::split(stream);
                let mut reader = BufReader::new(read_half);

                // Subscribe to live state + events
                let sub_req = RequestEnvelope::subscribe(next_id);
                next_id += 1;
                if write_ndjson(&mut write_half, &sub_req).await.is_err() {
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
                            if write_ndjson(&mut write_half, &req).await.is_err() {
                                mark_disconnected(&state_tx);
                                break;
                            }
                        }
                    }
                }
            }
            Err(_) => {
                mark_disconnected(&state_tx);
                while cmd_rx.try_recv().is_ok() {}
            }
        }

        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(3));
    }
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
