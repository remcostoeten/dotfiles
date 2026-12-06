use todo_protocol::HookSpec;
use tokio::process::Command;

/// Dispatch a best-effort OS desktop notification.
pub async fn send_notification(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("notify-send")
            .arg("--app-name=todo")
            .arg("--urgency=normal")
            .arg(title)
            .arg(body)
            .status()
            .await;
    }

    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "display notification {:?} with title {:?}",
            body, title
        );
        let _ = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .status()
            .await;
    }

    #[cfg(target_os = "windows")]
    {
        let _ = (title, body);
    }
}

/// Execute a user-supplied `--run <cmd>` hook asynchronously without blocking the daemon.
pub fn spawn_hook(hook: HookSpec) {
    tokio::spawn(async move {
        #[cfg(windows)]
        let mut cmd = {
            let mut c = Command::new("cmd");
            c.args(["/C", &hook.command]);
            c
        };

        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", &hook.command]);
            c
        };

        if let Some(ref cwd) = hook.cwd {
            cmd.current_dir(cwd);
        }

        match cmd.status().await {
            Ok(status) if status.success() => {}
            Ok(status) => {
                eprintln!("[todod] hook '{}' exited with {status}", hook.command);
            }
            Err(err) => {
                eprintln!("[todod] hook '{}' failed to start: {err}", hook.command);
            }
        }
    });
}
