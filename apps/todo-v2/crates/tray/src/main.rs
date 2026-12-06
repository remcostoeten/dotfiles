mod icons;
mod instance;
mod ipc;
mod model;
mod platform;

use clap::Parser;
use instance::{LockStatus, SingleInstanceGuard};
use model::{TrayAction, TraySnapshot};
use std::process::{Command as ProcessCommand, Stdio};
use todo_ipc::IpcEndpoint;
use tokio::sync::{mpsc, watch};

#[derive(Debug, Parser)]
#[command(name = "todo-tray", about = "todo v2 native cross-OS system tray")]
struct Args {
    /// Override daemon IPC socket / Named Pipe endpoint
    #[arg(long)]
    socket: Option<String>,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("[todo-tray] fatal: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let endpoint = args
        .socket
        .map(IpcEndpoint::from_raw)
        .unwrap_or_else(todo_ipc::default_endpoint);

    // Cross-OS single-instance lock so duplicate tray icons never spawn for the same daemon.
    let _instance_guard = match SingleInstanceGuard::try_acquire(&endpoint)? {
        LockStatus::Acquired(guard) => guard,
        LockStatus::AlreadyRunning => {
            eprintln!("[todo-tray] another instance is already running for {endpoint}; exiting");
            return Ok(());
        }
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let (state_tx, state_rx) = watch::channel(TraySnapshot::default());
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<TrayAction>();
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();

    rt.spawn(async move {
        while let Some(action) = action_rx.recv().await {
            match action {
                TrayAction::SendCommand(cmd) => {
                    let _ = cmd_tx.send(cmd);
                }
                TrayAction::OpenApp => {
                    launch_app();
                }
                TrayAction::Quit => break,
            }
        }
    });

    rt.spawn(ipc::run_ipc_loop(endpoint, state_tx, cmd_rx));

    // Run OS-native tray UI on the main thread (required by macOS AppKit / Windows Win32)
    platform::run(rt.handle().clone(), state_rx, action_tx)
}

/// Launches a user-configured GUI/TUI command (`TODO_V2_APP_CMD`) or opens the local web/app
/// URL (`TODO_V2_APP_URL`, default `http://127.0.0.1:8787`) via the OS default opener.
fn launch_app() {
    if let Ok(custom) = std::env::var("TODO_V2_APP_CMD") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            #[cfg(windows)]
            let res = ProcessCommand::new("cmd")
                .args(["/C", trimmed])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            #[cfg(not(windows))]
            let res = ProcessCommand::new("/bin/sh")
                .args(["-c", trimmed])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();

            if let Err(err) = res {
                eprintln!("[todo-tray] failed to launch TODO_V2_APP_CMD '{trimmed}': {err}");
            }
            return;
        }
    }

    let url = std::env::var("TODO_V2_APP_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:8787".into());

    #[cfg(target_os = "macos")]
    let res = ProcessCommand::new("open")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(target_os = "windows")]
    let res = ProcessCommand::new("cmd")
        .args(["/C", "start", "", &url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let res = ProcessCommand::new("xdg-open")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    if let Err(err) = res {
        eprintln!("[todo-tray] failed to open app url '{url}': {err}");
    }
}
