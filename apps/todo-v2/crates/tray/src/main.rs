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

/// Launches the best available GUI surface when clicking "Open App" in the tray:
/// 1. `TODO_V2_APP_CMD` override if set
/// 2. Installed native Tauri desktop app (`todo-desktop` sibling / PATH, or macOS `todo-v2.app`)
/// 3. `TODO_V2_APP_URL` override if set
/// 4. Live local `todod --http` URL with auto-attached local bearer token (`/?token=...`)
/// 5. Fallback `http://127.0.0.1:4193`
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

    if let Some(desktop_bin) = find_desktop_binary() {
        let mut cmd = ProcessCommand::new(&desktop_bin);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        }
        match cmd.spawn() {
            Ok(_) => return,
            Err(err) => {
                eprintln!(
                    "[todo-tray] failed to launch desktop app '{}': {err}",
                    desktop_bin.display()
                );
            }
        }
    }

    #[cfg(target_os = "macos")]
    if let Some(app_bundle) = find_macos_app_bundle() {
        if ProcessCommand::new("open")
            .arg(&app_bundle)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return;
        }
    }

    let url = resolve_web_app_url();
    open_url_in_browser(&url);
}

fn find_desktop_binary() -> Option<std::path::PathBuf> {
    let exe_name = if cfg!(windows) {
        "todo-desktop.exe"
    } else {
        "todo-desktop"
    };

    if let Ok(exe) = std::env::current_exe()
        && let Some(sibling) = exe.parent().map(|d| d.join(exe_name))
        && sibling.exists()
    {
        return Some(sibling);
    }

    if let Some(path_os) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_os) {
            let candidate = dir.join(exe_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    None
}

#[cfg(target_os = "macos")]
fn find_macos_app_bundle() -> Option<std::path::PathBuf> {
    let mut candidates = vec![std::path::PathBuf::from("/Applications/todo-v2.app")];
    if let Ok(home) = std::env::var("HOME") {
        candidates.insert(
            0,
            std::path::PathBuf::from(home)
                .join("Applications")
                .join("todo-v2.app"),
        );
    }
    candidates.into_iter().find(|p| p.exists())
}

fn resolve_web_app_url() -> String {
    if let Ok(url) = std::env::var("TODO_V2_APP_URL")
        && !url.trim().is_empty()
    {
        return url.trim().to_string();
    }

    let base_url = std::fs::read_to_string(todo_ipc::http_addr_path())
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:4193".to_string());

    if let Ok(token) = std::fs::read_to_string(todo_ipc::http_token_path()) {
        let token = token.trim();
        if !token.is_empty() {
            return format!("{base_url}/?token={token}");
        }
    }

    base_url
}

fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let res = ProcessCommand::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(target_os = "windows")]
    let res = ProcessCommand::new("cmd")
        .args(["/C", "start", "", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let res = ProcessCommand::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    if let Err(err) = res {
        eprintln!("[todo-tray] failed to open app url '{url}': {err}");
    }
}
