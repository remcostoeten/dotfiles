mod icons;
mod ipc;
mod model;
mod platform;

use clap::Parser;
use model::{TrayAction, TraySnapshot};
use std::path::PathBuf;
use tokio::sync::{mpsc, watch};

#[derive(Debug, Parser)]
#[command(name = "todo-tray", about = "todo v2 native cross-OS system tray")]
struct Args {
    /// Override daemon IPC socket path
    #[arg(long)]
    socket: Option<PathBuf>,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("[todo-tray] fatal: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let socket_path = args.socket.unwrap_or_else(ipc::default_socket_path);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let (state_tx, state_rx) = watch::channel(TraySnapshot::default());
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<TrayAction>();
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();

    // Forward tray menu actions -> IPC command queue
    rt.spawn(async move {
        while let Some(action) = action_rx.recv().await {
            match action {
                TrayAction::SendCommand(cmd) => {
                    let _ = cmd_tx.send(cmd);
                }
                TrayAction::Quit => break,
            }
        }
    });

    // Persistent auto-reconnecting subscriber to `todod`
    rt.spawn(ipc::run_ipc_loop(socket_path, state_tx, cmd_rx));

    // Run OS-native tray UI on the main thread (required by macOS AppKit / Windows Win32)
    platform::run(rt.handle().clone(), state_rx, action_tx)
}
