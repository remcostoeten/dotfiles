use crate::paths::IpcEndpoint;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command as ProcessCommand, Stdio};
use std::thread;
use std::time::Duration;
use todo_protocol::{RequestEnvelope, ResponseEnvelope, ServerMessage};

#[cfg(unix)]
type InnerStream = std::os::unix::net::UnixStream;

#[cfg(windows)]
type InnerStream = std::fs::File;

/// Lightweight synchronous local IPC client for CLI usage (zero async runtime overhead).
pub struct SyncClient {
    stream: InnerStream,
    next_id: u64,
}

impl SyncClient {
    pub fn connect(endpoint: &IpcEndpoint) -> io::Result<Self> {
        let stream = connect_inner(endpoint)?;
        Ok(Self { stream, next_id: 1 })
    }

    pub fn connect_or_spawn(endpoint: &IpcEndpoint, auto_start: bool) -> Result<Self, String> {
        if let Ok(client) = Self::connect(endpoint) {
            return Ok(client);
        }

        if !auto_start {
            return Err(format!(
                "todod is not running at {} (run `todod` or let `todo` auto-start it)",
                endpoint
            ));
        }

        spawn_daemon_detached(endpoint)?;

        for _ in 0..40 {
            thread::sleep(Duration::from_millis(25));
            if let Ok(client) = Self::connect(endpoint) {
                return Ok(client);
            }
        }

        Err(format!(
            "timed out waiting for todod to listen on {}",
            endpoint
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

        let mut reader = BufReader::new(&mut self.stream);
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

        read_lines_loop(self.stream, |line| {
            if let Ok(msg) = serde_json::from_str::<ServerMessage>(line) {
                on_message(msg);
            }
        })
    }
}

fn read_lines_loop<R: Read, F: FnMut(&str)>(reader: R, mut on_line: F) -> Result<(), String> {
    let reader = BufReader::new(reader);
    for line in reader.lines() {
        let line = line.map_err(|e| format!("stream interrupted: {e}"))?;
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            on_line(trimmed);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn connect_inner(endpoint: &IpcEndpoint) -> io::Result<InnerStream> {
    std::os::unix::net::UnixStream::connect(endpoint.as_path())
}

#[cfg(windows)]
fn connect_inner(endpoint: &IpcEndpoint) -> io::Result<InnerStream> {
    const ERROR_PIPE_BUSY: i32 = 231;

    for attempt in 0..20 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(endpoint.as_str())
        {
            Ok(pipe) => return Ok(pipe),
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 19 => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(err) => return Err(err),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        format!("named pipe busy: {}", endpoint),
    ))
}

fn spawn_daemon_detached(endpoint: &IpcEndpoint) -> Result<(), String> {
    let exe_name = if cfg!(windows) { "todod.exe" } else { "todod" };
    let daemon_bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join(exe_name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(exe_name));

    let mut cmd = ProcessCommand::new(&daemon_bin);
    cmd.arg("--socket")
        .arg(endpoint.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Detach from the invoking terminal's process group so Ctrl-C doesn't kill todod.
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

    cmd.spawn()
        .map_err(|e| format!("failed to auto-start '{}': {e}", daemon_bin.display()))?;
    Ok(())
}
