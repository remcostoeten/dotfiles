use std::fmt;
use std::path::{Path, PathBuf};

/// Platform-agnostic local IPC endpoint:
/// - Unix (Linux / BSD / macOS): Unix Domain Socket filesystem path
/// - Windows: local Named Pipe path (`\\.\pipe\todo-v2-<user>`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcEndpoint(String);

impl IpcEndpoint {
    pub fn from_raw(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn from_path(path: impl AsRef<Path>) -> Self {
        Self(path.as_ref().to_string_lossy().into_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn as_path(&self) -> &Path {
        Path::new(&self.0)
    }
}

impl fmt::Display for IpcEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// OS-agnostic persistent data directory (`todo.db` lives here).
/// Always overridable via `TODO_V2_DATA_DIR`.
pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("TODO_V2_DATA_DIR")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("todo-v2");
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.is_empty()
        {
            return PathBuf::from(appdata).join("todo-v2");
        }
        if let Ok(profile) = std::env::var("USERPROFILE")
            && !profile.is_empty()
        {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Roaming")
                .join("todo-v2");
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("todo-v2");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("todo-v2");
        }
    }

    PathBuf::from(".todo-v2")
}

pub fn db_path() -> PathBuf {
    data_dir().join("todo.db")
}

/// Persisted locally generated bearer token for the opt-in HTTP/WebSocket transport.
pub fn http_token_path() -> PathBuf {
    data_dir().join("http.token")
}

/// Active HTTP endpoint written by `todod --http` so local clients (e.g. Tauri) can discover it.
pub fn http_addr_path() -> PathBuf {
    data_dir().join("http.addr")
}

/// OS-agnostic default IPC endpoint.
/// Always overridable via `TODO_V2_SOCKET`.
pub fn default_endpoint() -> IpcEndpoint {
    if let Ok(custom) = std::env::var("TODO_V2_SOCKET")
        && !custom.trim().is_empty()
    {
        return IpcEndpoint::from_raw(custom);
    }

    #[cfg(windows)]
    {
        return IpcEndpoint::from_raw(format!(r"\\.\pipe\todo-v2-{}", current_user_tag()));
    }

    #[cfg(not(windows))]
    {
        if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR")
            && !runtime.is_empty()
        {
            let p = PathBuf::from(runtime).join("todo-v2").join("todod.sock");
            return IpcEndpoint::from_path(p);
        }

        let p = std::env::temp_dir()
            .join(format!("todo-v2-{}", current_user_tag()))
            .join("todod.sock");
        IpcEndpoint::from_path(p)
    }
}

fn current_user_tag() -> String {
    let raw = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".into());
    let sanitized: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if sanitized.is_empty() {
        "user".into()
    } else {
        sanitized
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_display_and_path_roundtrip() {
        let ep = IpcEndpoint::from_raw("/tmp/test-todod.sock");
        assert_eq!(ep.as_str(), "/tmp/test-todod.sock");
        assert_eq!(ep.to_string(), "/tmp/test-todod.sock");
        assert_eq!(ep.as_path(), Path::new("/tmp/test-todod.sock"));
    }

    #[test]
    fn default_endpoint_is_non_empty() {
        let ep = default_endpoint();
        assert!(!ep.as_str().is_empty());
    }
}
