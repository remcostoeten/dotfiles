use todo_protocol::HookSpec;
use tokio::process::Command;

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
