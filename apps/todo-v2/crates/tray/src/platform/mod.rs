use crate::model::{TrayAction, TraySnapshot};
use tokio::sync::{mpsc, watch};

#[cfg(target_os = "linux")]
mod linux;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop;

pub fn run(
    rt: tokio::runtime::Handle,
    state_rx: watch::Receiver<TraySnapshot>,
    action_tx: mpsc::UnboundedSender<TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "linux")]
    {
        return rt.block_on(linux::run(state_rx, action_tx));
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        return desktop::run(rt, state_rx, action_tx);
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (rt, state_rx, action_tx);
        Err("unsupported platform for todo-tray".into())
    }
}
