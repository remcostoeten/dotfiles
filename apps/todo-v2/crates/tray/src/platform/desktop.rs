use crate::icons::{ICON_SIZE, render_rgba};
use crate::model::{TrayAction, TrayMenuEntry, TraySnapshot, TrayViewModel};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tao::event::Event as TaoEvent;
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tokio::sync::{mpsc, watch};
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug)]
enum UserEvent {
    Refresh,
    MenuClicked(MenuId),
}

/// Runs native macOS Menu Bar (`NSStatusBar`) and Windows bottom taskbar (`Shell_NotifyIcon`)
/// using `tray-icon` + `tao` driven by the exact same `TrayViewModel`.
pub fn run(
    rt: tokio::runtime::Handle,
    mut state_rx: watch::Receiver<TraySnapshot>,
    action_tx: mpsc::UnboundedSender<TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Forward native menu clicks into the event loop
    let menu_proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let _ = menu_proxy.send_event(UserEvent::MenuClicked(event.id));
    })));

    // Wake the native event loop whenever `todod` pushes new state or a countdown ticks
    let latest_state = state_rx.clone();
    rt.spawn(async move {
        loop {
            let needs_tick = state_rx.borrow().has_live_countdown();
            if needs_tick {
                tokio::select! {
                    res = state_rx.changed() => {
                        if res.is_err() { break; }
                    }
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
            } else if state_rx.changed().await.is_err() {
                break;
            }
            let _ = proxy.send_event(UserEvent::Refresh);
        }
    });

    let initial_view = latest_state.borrow().build_view(Utc::now());
    let (initial_menu, mut action_map) = build_native_menu(&initial_view)?;
    let mut tray = create_tray(&initial_view, initial_menu)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            TaoEvent::UserEvent(UserEvent::Refresh) => {
                let view = latest_state.borrow().build_view(Utc::now());
                if let Ok((menu, new_map)) = build_native_menu(&view) {
                    apply_tray_update(&mut tray, &view, menu);
                    action_map = new_map;
                }
            }
            TaoEvent::UserEvent(UserEvent::MenuClicked(id)) => {
                if let Some(action) = action_map.get(&id).cloned() {
                    if action == TrayAction::Quit {
                        *control_flow = ControlFlow::Exit;
                    }
                    let _ = action_tx.send(action);
                }
            }
            _ => {}
        }
    });
}

fn create_tray(
    view: &TrayViewModel,
    menu: Menu,
) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let icon = Icon::from_rgba(render_rgba(view.visual_state), ICON_SIZE, ICON_SIZE)?;
    let tooltip = format!("{}\n{}", view.tooltip_title, view.tooltip_body);

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(tooltip)
        .with_icon(icon);

    #[cfg(target_os = "macos")]
    if let Some(ref title) = view.bar_label {
        builder = builder.with_title(title);
    }

    Ok(builder.build()?)
}

fn apply_tray_update(tray: &mut TrayIcon, view: &TrayViewModel, menu: Menu) {
    if let Ok(icon) = Icon::from_rgba(render_rgba(view.visual_state), ICON_SIZE, ICON_SIZE) {
        let _ = tray.set_icon(Some(icon));
    }
    let tooltip = format!("{}\n{}", view.tooltip_title, view.tooltip_body);
    let _ = tray.set_tooltip(Some(tooltip));
    tray.set_menu(Some(Box::new(menu)));

    #[cfg(target_os = "macos")]
    tray.set_title(view.bar_label.as_deref());
}

fn build_native_menu(
    view: &TrayViewModel,
) -> Result<(Menu, HashMap<MenuId, TrayAction>), Box<dyn std::error::Error>> {
    let menu = Menu::new();
    let mut actions = HashMap::new();
    for entry in &view.items {
        append_to_menu(&menu, entry, &mut actions)?;
    }
    Ok((menu, actions))
}

fn append_to_menu(
    menu: &Menu,
    entry: &TrayMenuEntry,
    actions: &mut HashMap<MenuId, TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    match entry {
        TrayMenuEntry::Header(label) => {
            let item = MenuItem::new(label, false, None);
            menu.append(&item)?;
        }
        TrayMenuEntry::Separator => {
            menu.append(&PredefinedMenuItem::separator())?;
        }
        TrayMenuEntry::Action { label, action } => {
            let item = MenuItem::new(label, true, None);
            actions.insert(item.id().clone(), action.clone());
            menu.append(&item)?;
        }
        TrayMenuEntry::CheckItem {
            label,
            checked,
            action,
        } => {
            let item = CheckMenuItem::new(label, true, *checked, None);
            actions.insert(item.id().clone(), action.clone());
            menu.append(&item)?;
        }
        TrayMenuEntry::Submenu { label, items } => {
            let sub = Submenu::new(label, true);
            for child in items {
                append_to_submenu(&sub, child, actions)?;
            }
            menu.append(&sub)?;
        }
    }
    Ok(())
}

fn append_to_submenu(
    sub: &Submenu,
    entry: &TrayMenuEntry,
    actions: &mut HashMap<MenuId, TrayAction>,
) -> Result<(), Box<dyn std::error::Error>> {
    match entry {
        TrayMenuEntry::Header(label) => {
            sub.append(&MenuItem::new(label, false, None))?;
        }
        TrayMenuEntry::Separator => {
            sub.append(&PredefinedMenuItem::separator())?;
        }
        TrayMenuEntry::Action { label, action } => {
            let item = MenuItem::new(label, true, None);
            actions.insert(item.id().clone(), action.clone());
            sub.append(&item)?;
        }
        TrayMenuEntry::CheckItem {
            label,
            checked,
            action,
        } => {
            let item = CheckMenuItem::new(label, true, *checked, None);
            actions.insert(item.id().clone(), action.clone());
            sub.append(&item)?;
        }
        TrayMenuEntry::Submenu { label, items } => {
            let nested = Submenu::new(label, true);
            for child in items {
                append_to_submenu(&nested, child, actions)?;
            }
            sub.append(&nested)?;
        }
    }
    Ok(())
}
