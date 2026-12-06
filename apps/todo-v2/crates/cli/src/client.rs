use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::thread;
use std::time::Duration;
use todo_protocol::{RequestEnvelope, ResponseEnvelope, ServerMessage};

#[cfg(unix)]
use std::os::unix::net::UnixStream;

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

#[cfg(unix)]
pub struct Client {
    stream: UnixStream,
    next_id: u64,
}

#[cfg(unix)]
impl Client {
    pub fn connect_or_spawn(sock: &Path, auto_start: bool) -> Result<Self, String> {
        if let Ok(stream) = UnixStream::connect(sock) {
            return Ok(Self { stream, next_id: 1 });
        }

        if !auto_start {
            return Err(format!(
                "todod is not running at {} (run `todod` or let `todo` auto-start it)",
                sock.display()
            ));
        }

        spawn_daemon(sock)?;

        for _ in 0..40 {
            thread::sleep(Duration::from_millis(25));
            if let Ok(stream) = UnixStream::connect(sock) {
                return Ok(Self { stream, next_id: 1 });
            }
        }

        Err(format!(
            "timed out waiting for todod to listen on {}",
            sock.display()
        ))
    }

    pub fn send(&mut self, mut req: RequestEnvelope) -> Result<ResponseEnvelope, String> {
        req.id = self.next_id;
        self.next_id += 1;

        let mut payload = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
        payload.push(b'\n');
        self.stream
            .write_all(&payload)
            .map_err(|e| format!("failed to write to todod: {e}"))?;
        self.stream
            .flush()
            .map_err(|e| format!("failed to flush to todod: {e}"))?;

        let mut reader = BufReader::new(&self.stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| format!("failed to read response from todod: {e}"))?;

        if line.trim().is_empty() {
            return Err("todod closed the connection without responding".into());
        }

        let msg: ServerMessage = serde_json::from_str(&line)
            .map_err(|e| format!("invalid response from todod: {e}"))?;
        match msg {
            ServerMessage::Response(resp) => Ok(resp),
            ServerMessage::Event { .. } => Err("unexpected event before response".into()),
        }
    }

    pub fn subscribe_stream<F>(mut self, mut on_message: F) -> Result<(), String>
    where
        F: FnMut(ServerMessage),
    {
        let req = RequestEnvelope::subscribe(self.next_id);
        let mut payload = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
        payload.push(b'\n');
        self.stream
            .write_all(&payload)
            .map_err(|e| format!("failed to subscribe: {e}"))?;
        self.stream.flush().map_err(|e| e.to_string())?;

        let reader = BufReader::new(self.stream);
        for line in reader.lines() {
            let line = line.map_err(|e| format!("stream interrupted: {e}"))?;
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(msg) = serde_json::from_str::<ServerMessage>(&line) {
                on_message(msg);
            }
        }
        Ok(())
    }
}

fn spawn_daemon(sock: &Path) -> Result<(), String> {
    let daemon_bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("todod")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("todod"));

    let mut cmd = ProcessCommand::new(&daemon_bin);
    cmd.arg("--socket")
        .arg(sock)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    cmd.spawn()
        .map_err(|e| format!("failed to auto-start '{}': {e}", daemon_bin.display()))?;
    Ok(())
}
