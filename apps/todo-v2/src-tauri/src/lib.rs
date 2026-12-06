use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredDaemon {
    pub base_url: String,
    pub token: String,
}

/// Reads the local `todod --http` address and bearer token from `todo_ipc::data_dir()`,
/// so the desktop app connects automatically without manual token copy-paste.
#[tauri::command]
fn discover_daemon() -> Option<DiscoveredDaemon> {
    let token = std::fs::read_to_string(todo_ipc::http_token_path()).ok()?;
    let token = token.trim().to_string();
    if token.is_empty() {
        return None;
    }

    let base_url = std::fs::read_to_string(todo_ipc::http_addr_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:4193".to_string());

    Some(DiscoveredDaemon { base_url, token })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![discover_daemon])
        .run(tauri::generate_context!())
        .expect("error while running todo-v2 desktop application");
}
