use crate::paths::IpcEndpoint;
use serde::Serialize;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};

#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};

#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions};

/// Cross-platform async local IPC stream (Unix Domain Socket on Unix, Named Pipe on Windows).
pub struct AsyncIpcStream {
    #[cfg(unix)]
    inner: UnixStream,
    #[cfg(windows)]
    inner: WindowsPipeStream,
}

#[cfg(windows)]
enum WindowsPipeStream {
    Server(NamedPipeServer),
    Client(NamedPipeClient),
}

impl AsyncRead for AsyncIpcStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        #[cfg(unix)]
        {
            Pin::new(&mut self.inner).poll_read(cx, buf)
        }
        #[cfg(windows)]
        {
            match &mut self.inner {
                WindowsPipeStream::Server(s) => Pin::new(s).poll_read(cx, buf),
                WindowsPipeStream::Client(c) => Pin::new(c).poll_read(cx, buf),
            }
        }
    }
}

impl AsyncWrite for AsyncIpcStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        #[cfg(unix)]
        {
            Pin::new(&mut self.inner).poll_write(cx, buf)
        }
        #[cfg(windows)]
        {
            match &mut self.inner {
                WindowsPipeStream::Server(s) => Pin::new(s).poll_write(cx, buf),
                WindowsPipeStream::Client(c) => Pin::new(c).poll_write(cx, buf),
            }
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        #[cfg(unix)]
        {
            Pin::new(&mut self.inner).poll_flush(cx)
        }
        #[cfg(windows)]
        {
            match &mut self.inner {
                WindowsPipeStream::Server(s) => Pin::new(s).poll_flush(cx),
                WindowsPipeStream::Client(c) => Pin::new(c).poll_flush(cx),
            }
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        #[cfg(unix)]
        {
            Pin::new(&mut self.inner).poll_shutdown(cx)
        }
        #[cfg(windows)]
        {
            match &mut self.inner {
                WindowsPipeStream::Server(s) => Pin::new(s).poll_shutdown(cx),
                WindowsPipeStream::Client(c) => Pin::new(c).poll_shutdown(cx),
            }
        }
    }
}

/// Cross-platform async local IPC listener used by `todod`.
pub struct AsyncIpcListener {
    endpoint: IpcEndpoint,
    #[cfg(unix)]
    listener: UnixListener,
    #[cfg(unix)]
    owns_socket_file: bool,
    #[cfg(windows)]
    next_server: NamedPipeServer,
}

impl AsyncIpcListener {
    pub async fn bind(endpoint: IpcEndpoint) -> io::Result<Self> {
        #[cfg(unix)]
        {
            // Support init-system socket activation (e.g. systemd `todod.socket`, launchd)
            // when `LISTEN_FDS >= 1` and `LISTEN_PID == current pid`.
            if let Some(std_listener) = take_inherited_unix_listener()? {
                std_listener.set_nonblocking(true)?;
                let listener = UnixListener::from_std(std_listener)?;
                return Ok(Self {
                    endpoint,
                    listener,
                    owns_socket_file: false,
                });
            }

            use std::os::unix::fs::PermissionsExt;

            let path = endpoint.as_path();
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }

            if path.exists() {
                if UnixStream::connect(path).await.is_ok() {
                    return Err(io::Error::new(
                        io::ErrorKind::AddrInUse,
                        format!("todod is already running on {}", endpoint),
                    ));
                }
                let _ = std::fs::remove_file(path);
            }

            let listener = UnixListener::bind(path)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            Ok(Self {
                endpoint,
                listener,
                owns_socket_file: true,
            })
        }

        #[cfg(windows)]
        {
            let server = ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create(endpoint.as_str())
                .map_err(|err| {
                    if err.kind() == io::ErrorKind::PermissionDenied
                        || err.raw_os_error() == Some(5)
                    {
                        io::Error::new(
                            io::ErrorKind::AddrInUse,
                            format!("todod is already running on {}", endpoint),
                        )
                    } else {
                        err
                    }
                })?;

            Ok(Self {
                endpoint,
                next_server: server,
            })
        }
    }

    pub async fn accept(&mut self) -> io::Result<AsyncIpcStream> {
        #[cfg(unix)]
        {
            let (stream, _) = self.listener.accept().await?;
            Ok(AsyncIpcStream { inner: stream })
        }

        #[cfg(windows)]
        {
            self.next_server.connect().await?;
            let replacement = ServerOptions::new()
                .reject_remote_clients(true)
                .create(self.endpoint.as_str())?;
            let connected = std::mem::replace(&mut self.next_server, replacement);
            Ok(AsyncIpcStream {
                inner: WindowsPipeStream::Server(connected),
            })
        }
    }

    pub fn endpoint(&self) -> &IpcEndpoint {
        &self.endpoint
    }
}

#[cfg(unix)]
fn take_inherited_unix_listener() -> io::Result<Option<std::os::unix::net::UnixListener>> {
    use std::os::unix::io::FromRawFd;

    let Ok(pid_str) = std::env::var("LISTEN_PID") else {
        return Ok(None);
    };
    let Ok(fds_str) = std::env::var("LISTEN_FDS") else {
        return Ok(None);
    };

    let pid: u32 = pid_str.trim().parse().unwrap_or(0);
    let fds: u32 = fds_str.trim().parse().unwrap_or(0);
    if pid != std::process::id() || fds < 1 {
        return Ok(None);
    }

    // SD_LISTEN_FDS_START is always fd 3 per the sd_listen_fds protocol.
    // Safety: init system passed fd 3 specifically to this process (verified by LISTEN_PID).
    let listener = unsafe { std::os::unix::net::UnixListener::from_raw_fd(3) };
    Ok(Some(listener))
}

#[cfg(unix)]
impl Drop for AsyncIpcListener {
    fn drop(&mut self) {
        if self.owns_socket_file {
            let _ = std::fs::remove_file(self.endpoint.as_path());
        }
    }
}

/// Connects asynchronously to `todod` (used by `todo-tray` and async clients).
pub async fn connect_async(endpoint: &IpcEndpoint) -> io::Result<AsyncIpcStream> {
    #[cfg(unix)]
    {
        let stream = UnixStream::connect(endpoint.as_path()).await?;
        Ok(AsyncIpcStream { inner: stream })
    }

    #[cfg(windows)]
    {
        const ERROR_PIPE_BUSY: i32 = 231;

        for attempt in 0..20 {
            match ClientOptions::new().open(endpoint.as_str()) {
                Ok(client) => {
                    return Ok(AsyncIpcStream {
                        inner: WindowsPipeStream::Client(client),
                    });
                }
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 19 => {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(err) => return Err(err),
            }
        }

        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            format!("named pipe busy: {}", endpoint),
        ))
    }
}

/// Writes one JSON message terminated by `\n` (NDJSON frame) and flushes.
pub async fn write_ndjson<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value).map_err(io::Error::other)?;
    bytes.push(b'\n');
    writer.write_all(&bytes).await?;
    writer.flush().await
}
