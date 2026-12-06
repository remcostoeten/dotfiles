use serde::Serialize;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::process::{Command as ProcessCommand, Stdio};
use std::time::Duration;
use todo_ipc::SyncClient;
use todo_protocol::{Query, QueryResult, RequestEnvelope, ResponsePayload};

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredDaemon {
    pub base_url: String,
    pub token: String,
}

fn read_local_http_credentials() -> Option<DiscoveredDaemon> {
    let token = std::fs::read_to_string(todo_ipc::http_token_path()).ok()?;
    let token = token.trim().to_string();
    if token.is_empty() {
        return None;
    }

    let base_url = std::fs::read_to_string(todo_ipc::http_addr_path())
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:4193".to_string());

    Some(DiscoveredDaemon { base_url, token })
}

fn is_http_reachable(base_url: &str) -> bool {
    let host_port = base_url
        .trim()
        .strip_prefix("http://")
        .or_else(|| base_url.trim().strip_prefix("https://"))
        .unwrap_or(base_url)
        .split('/')
        .next()
        .unwrap_or("");
    if host_port.is_empty() {
        return false;
    }
    let Ok(addrs) = host_port.to_socket_addrs() else {
        return false;
    };
    let timeout = Duration::from_millis(150);
    for addr in addrs.collect::<Vec<SocketAddr>>() {
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            return true;
        }
    }
    false
}

fn query_ipc_http_url() -> Option<Option<String>> {
    let endpoint = todo_ipc::default_endpoint();
    let mut client = SyncClient::connect(&endpoint).ok()?;
    let resp = client
        .send(RequestEnvelope::query(1, Query::DaemonInfo))
        .ok()?;
    if !resp.ok {
        return None;
    }
    match resp.result {
        Some(ResponsePayload::Query(QueryResult::DaemonInfo(info))) => Some(info.http_url),
        _ => None,
    }
}

fn find_todod_binary() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "todod.exe" } else { "todod" };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(sibling) = exe.parent().map(|d| d.join(exe_name))
            && sibling.exists()
        {
            return Some(sibling);
        }
        // Support `cargo tauri dev` where todo-desktop lives in src-tauri/target/{debug,release}
        // while todod lives in workspace target/{release,debug}.
        if let Some(repo_root) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            for profile in ["release", "debug"] {
                let candidate = repo_root.join("target").join(profile).join(exe_name);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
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

fn spawn_todod_http_detached() -> bool {
    let Some(todod_bin) = find_todod_binary() else {
        return false;
    };

    let mut cmd = ProcessCommand::new(&todod_bin);
    cmd.args(["--http", "127.0.0.1:4193"])
        .stdin(Stdio::null())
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

    cmd.spawn().is_ok()
}

/// Discovers a live local `todod --http` endpoint + bearer token, auto-starting
/// `todod --http` detached when no daemon is running yet so the desktop app connects
/// seamlessly out of the box.
#[tauri::command]
fn discover_daemon() -> Option<DiscoveredDaemon> {
    // 1. Fast path: local HTTP credentials already exist and port responds.
    if let Some(creds) = read_local_http_credentials()
        && is_http_reachable(&creds.base_url)
    {
        return Some(creds);
    }

    // 2. Inspect local IPC daemon state before spawning.
    match query_ipc_http_url() {
        Some(Some(http_url)) => {
            let token = std::fs::read_to_string(todo_ipc::http_token_path())
                .ok()?
                .trim()
                .to_string();
            if !token.is_empty() && is_http_reachable(&http_url) {
                return Some(DiscoveredDaemon {
                    base_url: http_url,
                    token,
                });
            }
            return None;
        }
        Some(None) => {
            eprintln!(
                "[todo-desktop] todod is running without --http; run `todo daemon install --with-tray --http` or start `todod --http`"
            );
            return None;
        }
        None => {}
    }

    // 3. No daemon running yet: auto-start `todod --http` detached and wait for readiness.
    if !spawn_todod_http_detached() {
        return None;
    }

    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(creds) = read_local_http_credentials()
            && is_http_reachable(&creds.base_url)
        {
            return Some(creds);
        }
    }

    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![discover_daemon])
        .run(tauri::generate_context!())
        .expect("error while running todo-v2 desktop application");
}
