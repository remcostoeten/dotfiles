use std::path::PathBuf;

/// OS-agnostic data directory (`todo.db` lives here).
/// Overridable via `TODO_V2_DATA_DIR`.
pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("TODO_V2_DATA_DIR") {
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
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("todo-v2");
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("todo-v2");
            }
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

/// OS-agnostic IPC socket path.
/// Overridable via `TODO_V2_SOCKET`.
pub fn socket_path() -> PathBuf {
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
