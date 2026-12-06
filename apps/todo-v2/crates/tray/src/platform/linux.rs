use crate::icons::{ICON_SIZE, render_argb32};
use crate::model::{TrayAction, TrayMenuEntry, TraySnapshot, TrayViewModel, TrayVisualState};
use chrono::Utc;
use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
use ksni::{Icon, MenuItem, Status, ToolTip, Tray, TrayMethods};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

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
        self.view
            .items
            .iter()
            .map(convert_entry)
            .collect()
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

pub async fn run(
    mut state_rx: watch::Receiver<TraySnapshot>,
    action_tx: mpsc::UnboundedSender<TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (quit_tx, mut quit_rx) = mpsc::unbounded_channel::<()>();

    let initial = state_rx.borrow().clone();
    let tray = LinuxTray {
        view: initial.build_view(Utc::now()),
        action_tx,
        quit_tx,
    };

    let handle = tray.spawn().await?;
    eprintln!("[todo-tray] registered StatusNotifierItem on D-Bus (KDE Plasma / Waybar)");

    let mut sigterm =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;

    loop {
        let needs_tick = state_rx.borrow().has_live_countdown();

        if needs_tick {
            tokio::select! {
                changed = state_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let snap = state_rx.borrow().clone();
                    let next_view = snap.build_view(Utc::now());
                    let _ = handle.update(|t| t.view = next_view).await;
                }
                _ = tokio::time::sleep(Duration::from_secs(1)) => {
                    let snap = state_rx.borrow().clone();
                    let next_view = snap.build_view(Utc::now());
                    let _ = handle.update(|t| t.view = next_view).await;
                }
                _ = quit_rx.recv() => break,
                _ = tokio::signal::ctrl_c() => break,
                _ = sigterm.recv() => break,
            }
        } else {
            tokio::select! {
                changed = state_rx.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let snap = state_rx.borrow().clone();
                    let next_view = snap.build_view(Utc::now());
                    let _ = handle.update(|t| t.view = next_view).await;
                }
                _ = quit_rx.recv() => break,
                _ = tokio::signal::ctrl_c() => break,
                _ = sigterm.recv() => break,
            }
        }
    }

    handle.shutdown().await;
    Ok(())
}
