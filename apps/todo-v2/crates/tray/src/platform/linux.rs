use crate::icons::{ICON_SIZE, render_argb32};
use crate::model::{TrayAction, TrayMenuEntry, TraySnapshot, TrayViewModel, TrayVisualState};
use chrono::Utc;
use futures_util::StreamExt;
use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
use ksni::{Handle, Icon, MenuItem, Status, ToolTip, Tray, TrayMethods};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

const SNI_WATCHER_BUS_NAME: &str = "org.kde.StatusNotifierWatcher";

struct LinuxTray {
    view: TrayViewModel,
    action_tx: mpsc::UnboundedSender<TrayAction>,
    quit_tx: mpsc::UnboundedSender<()>,
}

impl Tray for LinuxTray {
    fn id(&self) -> String {
        "todo-v2".into()
    }

    fn title(&self) -> String {
        self.view
            .bar_label
            .clone()
            .unwrap_or_else(|| "todo".into())
    }

    fn status(&self) -> Status {
        match self.view.visual_state {
            TrayVisualState::Ringing => Status::NeedsAttention,
            _ => Status::Active,
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon {
            width: ICON_SIZE as i32,
            height: ICON_SIZE as i32,
            data: render_argb32(self.view.visual_state),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.view.tooltip_title.clone(),
            description: self.view.tooltip_body.clone(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        self.view.items.iter().map(convert_entry).collect()
    }
}

fn convert_entry(entry: &TrayMenuEntry) -> MenuItem<LinuxTray> {
    match entry {
        TrayMenuEntry::Header(label) => StandardItem {
            label: label.clone(),
            enabled: false,
            ..Default::default()
        }
        .into(),

        TrayMenuEntry::Separator => MenuItem::Separator,

        TrayMenuEntry::Action { label, action } => {
            let act = action.clone();
            StandardItem {
                label: label.clone(),
                activate: Box::new(move |tray: &mut LinuxTray| {
                    if act == TrayAction::Quit {
                        let _ = tray.quit_tx.send(());
                    }
                    let _ = tray.action_tx.send(act.clone());
                }),
                ..Default::default()
            }
            .into()
        }

        TrayMenuEntry::CheckItem {
            label,
            checked,
            action,
        } => {
            let act = action.clone();
            CheckmarkItem {
                label: label.clone(),
                checked: *checked,
                activate: Box::new(move |tray: &mut LinuxTray| {
                    let _ = tray.action_tx.send(act.clone());
                }),
                ..Default::default()
            }
            .into()
        }

        TrayMenuEntry::Submenu { label, items } => SubMenu {
            label: label.clone(),
            submenu: items.iter().map(convert_entry).collect(),
            ..Default::default()
        }
        .into(),
    }
}

async fn spawn_tray(
    snap: &TraySnapshot,
    action_tx: &mpsc::UnboundedSender<TrayAction>,
    quit_tx: &mpsc::UnboundedSender<()>,
) -> Option<Handle<LinuxTray>> {
    let tray = LinuxTray {
        view: snap.build_view(Utc::now()),
        action_tx: action_tx.clone(),
        quit_tx: quit_tx.clone(),
    };
    match tray.spawn().await {
        Ok(h) => {
            eprintln!(
                "[todo-tray] registered StatusNotifierItem on D-Bus (KDE Plasma / Waybar / GNOME / XFCE)"
            );
            Some(h)
        }
        Err(err) => {
            eprintln!("[todo-tray] StatusNotifierItem spawn deferred: {err}");
            None
        }
    }
}

/// Subscribes to `org.freedesktop.DBus.NameOwnerChanged` on the session bus and notifies
/// whenever `org.kde.StatusNotifierWatcher` gets a new owner (Waybar reload, KDE Plasma
/// shell restart, Hyprland/Sway bar restart).
fn spawn_watcher_monitor(watcher_tx: mpsc::UnboundedSender<()>) {
    tokio::spawn(async move {
        let mut backoff = Duration::from_secs(1);
        loop {
            match watch_sni_owner(&watcher_tx).await {
                Ok(()) => backoff = Duration::from_secs(1),
                Err(err) => {
                    eprintln!("[todo-tray] D-Bus watcher monitor retry in {:?}: {err}", backoff);
                    tokio::time::sleep(backoff).await;
                    backoff = (backoff * 2).min(Duration::from_secs(30));
                }
            }
        }
    });
}

async fn watch_sni_owner(
    watcher_tx: &mpsc::UnboundedSender<()>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let conn = zbus::Connection::session().await?;
    let dbus = zbus::fdo::DBusProxy::new(&conn).await?;
    let mut stream = dbus.receive_name_owner_changed().await?;

    while let Some(signal) = stream.next().await {
        let Ok(args) = signal.args() else {
            continue;
        };
        if args.name().as_str() == SNI_WATCHER_BUS_NAME && !args.new_owner().is_none() {
            // Brief settle delay so the restarted bar finishes registering its watcher object.
            tokio::time::sleep(Duration::from_millis(250)).await;
            let _ = watcher_tx.send(());
        }
    }
    Ok(())
}

pub async fn run(
    mut state_rx: watch::Receiver<TraySnapshot>,
    action_tx: mpsc::UnboundedSender<TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (quit_tx, mut quit_rx) = mpsc::unbounded_channel::<()>();
    let (watcher_tx, mut watcher_rx) = mpsc::unbounded_channel::<()>();

    spawn_watcher_monitor(watcher_tx);

    let initial = state_rx.borrow().clone();
    let mut handle = spawn_tray(&initial, &action_tx, &quit_tx).await;

    let mut sigterm =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;

    loop {
        let needs_tick = state_rx.borrow().has_live_countdown();
        let needs_retry = handle.is_none();

        if needs_tick || needs_retry {
            let sleep_dur = if needs_tick {
                Duration::from_secs(1)
            } else {
                Duration::from_secs(5)
            };

            tokio::select! {
                changed = state_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let snap = state_rx.borrow().clone();
                    if let Some(ref h) = handle {
                        let next_view = snap.build_view(Utc::now());
                        let _ = h.update(|t| t.view = next_view).await;
                    } else {
                        handle = spawn_tray(&snap, &action_tx, &quit_tx).await;
                    }
                }
                Some(()) = watcher_rx.recv() => {
                    eprintln!("[todo-tray] StatusNotifierWatcher restarted — re-registering tray icon");
                    if let Some(old) = handle.take() {
                        old.shutdown().await;
                    }
                    let snap = state_rx.borrow().clone();
                    handle = spawn_tray(&snap, &action_tx, &quit_tx).await;
                }
                _ = tokio::time::sleep(sleep_dur) => {
                    let snap = state_rx.borrow().clone();
                    if let Some(ref h) = handle {
                        if needs_tick {
                            let next_view = snap.build_view(Utc::now());
                            let _ = h.update(|t| t.view = next_view).await;
                        }
                    } else {
                        handle = spawn_tray(&snap, &action_tx, &quit_tx).await;
                    }
                }
                _ = quit_rx.recv() => break,
                _ = tokio::signal::ctrl_c() => break,
                _ = sigterm.recv() => break,
            }
        } else {
            // Strictly 0% idle CPU: no periodic timer when idle and registered.
            tokio::select! {
                changed = state_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let snap = state_rx.borrow().clone();
                    if let Some(ref h) = handle {
                        let next_view = snap.build_view(Utc::now());
                        let _ = h.update(|t| t.view = next_view).await;
                    }
                }
                Some(()) = watcher_rx.recv() => {
                    eprintln!("[todo-tray] StatusNotifierWatcher restarted — re-registering tray icon");
                    if let Some(old) = handle.take() {
                        old.shutdown().await;
                    }
                    let snap = state_rx.borrow().clone();
                    handle = spawn_tray(&snap, &action_tx, &quit_tx).await;
                }
                _ = quit_rx.recv() => break,
                _ = tokio::signal::ctrl_c() => break,
                _ = sigterm.recv() => break,
            }
        }
    }

    if let Some(h) = handle {
        h.shutdown().await;
    }
    Ok(())
}
