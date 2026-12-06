use todo_protocol::{AlarmActionKind, Command, EntityRef};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationTarget {
    Alarm {
        alarm_id: Uuid,
        task_id: Option<Uuid>,
    },
    FocusEnded,
}

#[derive(Debug, Clone)]
pub struct NotificationRequest {
    pub title: String,
    pub body: String,
    pub target: NotificationTarget,
}

/// Translates a desktop notification button click (`action_key`) into a core `Command`.
pub fn action_to_command(target: &NotificationTarget, action_key: &str) -> Option<Command> {
    let NotificationTarget::Alarm { alarm_id, task_id } = target else {
        return None;
    };

    match action_key {
        "done" => task_id.map(|tid| Command::TaskComplete {
            id: EntityRef::Uuid(tid),
        }),
        "snooze_5m" => Some(Command::AlarmAction {
            id: EntityRef::Uuid(*alarm_id),
            action: AlarmActionKind::Snooze {
                duration: "5m".into(),
            },
        }),
        "dismiss" => Some(Command::AlarmAction {
            id: EntityRef::Uuid(*alarm_id),
            action: AlarmActionKind::Dismiss,
        }),
        _ => None,
    }
}

/// Cross-platform interactive desktop notification manager.
///
/// - **Linux**: Speaks `org.freedesktop.Notifications` directly over D-Bus (`zbus`)
///   with action buttons (`Done`, `Snooze 5m`, `Dismiss`) wired back to `todod`.
///   Works automatically with KDE Plasma, swaync, dunst, mako, GNOME, XFCE, etc.,
///   and degrades cleanly to a no-op on headless/SSH hosts.
/// - **macOS**: Dispatches native desktop notifications via `osascript`.
/// - **Windows**: Dispatches native WinRT Toast notifications via built-in PowerShell APIs.
pub struct NotificationManager {
    #[cfg(target_os = "linux")]
    backend: Option<linux::DbusBackend>,
}

impl NotificationManager {
    pub async fn new(action_tx: mpsc::UnboundedSender<Command>) -> Self {
        #[cfg(target_os = "linux")]
        {
            let backend = linux::DbusBackend::connect(action_tx).await;
            Self { backend }
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = action_tx;
            Self {}
        }
    }

    pub async fn send(&self, req: NotificationRequest) {
        #[cfg(target_os = "linux")]
        {
            if let Some(ref backend) = self.backend {
                backend.send(req).await;
            }
        }

        #[cfg(target_os = "macos")]
        {
            macos::send(req).await;
        }

        #[cfg(target_os = "windows")]
        {
            windows::send(req).await;
        }

        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = req;
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{NotificationRequest, NotificationTarget, action_to_command};
    use futures_util::StreamExt;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use todo_protocol::Command;
    use tokio::sync::mpsc;
    use zbus::zvariant::Value;

    #[zbus::proxy(
        interface = "org.freedesktop.Notifications",
        default_service = "org.freedesktop.Notifications",
        default_path = "/org/freedesktop/Notifications"
    )]
    trait Notifications {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            app_name: &str,
            replaces_id: u32,
            app_icon: &str,
            summary: &str,
            body: &str,
            actions: &[&str],
            hints: HashMap<&str, Value<'_>>,
            expire_timeout: i32,
        ) -> zbus::Result<u32>;

        #[zbus(signal)]
        fn action_invoked(&self, id: u32, action_key: String) -> zbus::Result<()>;

        #[zbus(signal)]
        fn notification_closed(&self, id: u32, reason: u32) -> zbus::Result<()>;
    }

    pub struct DbusBackend {
        proxy: NotificationsProxy<'static>,
        pending: Arc<Mutex<HashMap<u32, NotificationTarget>>>,
    }

    impl DbusBackend {
        pub async fn connect(action_tx: mpsc::UnboundedSender<Command>) -> Option<Self> {
            let conn = match zbus::Connection::session().await {
                Ok(c) => c,
                Err(_) => {
                    // Headless / SSH session without D-Bus session bus: graceful no-op.
                    return None;
                }
            };

            let proxy = match NotificationsProxy::new(&conn).await {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("[todod] desktop notifications unavailable: {err}");
                    return None;
                }
            };

            let pending: Arc<Mutex<HashMap<u32, NotificationTarget>>> =
                Arc::new(Mutex::new(HashMap::new()));

            let listen_proxy = proxy.clone();
            let listen_pending = Arc::clone(&pending);
            tokio::spawn(async move {
                let mut actions = match listen_proxy.receive_action_invoked().await {
                    Ok(s) => s,
                    Err(_) => return,
                };
                let mut closed = match listen_proxy.receive_notification_closed().await {
                    Ok(s) => s,
                    Err(_) => return,
                };

                loop {
                    tokio::select! {
                        Some(sig) = actions.next() => {
                            if let Ok(args) = sig.args() {
                                let target = {
                                    let mut map = listen_pending.lock().expect("pending lock");
                                    map.remove(&args.id)
                                };
                                if let Some(target) = target
                                    && let Some(cmd) = action_to_command(&target, &args.action_key)
                                {
                                    let _ = action_tx.send(cmd);
                                }
                            }
                        }
                        Some(sig) = closed.next() => {
                            if let Ok(args) = sig.args() {
                                let mut map = listen_pending.lock().expect("pending lock");
                                map.remove(&args.id);
                            }
                        }
                        else => break,
                    }
                }
            });

            Some(Self { proxy, pending })
        }

        pub async fn send(&self, req: NotificationRequest) {
            let actions: Vec<&str> = match &req.target {
                NotificationTarget::Alarm {
                    task_id: Some(_), ..
                } => vec![
                    "done",
                    "Done",
                    "snooze_5m",
                    "Snooze 5m",
                    "dismiss",
                    "Dismiss",
                ],
                NotificationTarget::Alarm { task_id: None, .. } => {
                    vec!["snooze_5m", "Snooze 5m", "dismiss", "Dismiss"]
                }
                NotificationTarget::FocusEnded => Vec::new(),
            };

            let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
            hints.insert("urgency", Value::U8(1));
            hints.insert("desktop-entry", Value::from("todo"));
            let category = match &req.target {
                NotificationTarget::Alarm {
                    task_id: Some(_), ..
                } => "reminder",
                NotificationTarget::Alarm { task_id: None, .. } => "alarm.ringing",
                NotificationTarget::FocusEnded => "presence",
            };
            hints.insert("category", Value::from(category));

            match self
                .proxy
                .notify(
                    "todo",
                    0,
                    "appointment-soon",
                    &req.title,
                    &req.body,
                    &actions,
                    hints,
                    -1,
                )
                .await
            {
                Ok(notif_id) => {
                    if !actions.is_empty() {
                        let mut map = self.pending.lock().expect("pending lock");
                        map.insert(notif_id, req.target);
                    }
                }
                Err(err) => {
                    eprintln!("[todod] failed to send desktop notification: {err}");
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::NotificationRequest;
    use tokio::process::Command;

    pub async fn send(req: NotificationRequest) {
        let script = format!(
            "display notification {:?} with title {:?}",
            req.body, req.title
        );
        let _ = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .status()
            .await;
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::NotificationRequest;
    use tokio::process::Command;

    pub async fn send(req: NotificationRequest) {
        let title = xml_escape(&req.title);
        let body = xml_escape(&req.body);
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
             $xml = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]::new(); \
             $xml.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{title}</text><text>{body}</text></binding></visual></toast>'); \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('todo-v2').Show($toast)"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .status()
            .await;
    }

    fn xml_escape(input: &str) -> String {
        input
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_notification_actions_to_protocol_commands() {
        let alarm_id = Uuid::nil();
        let task_id = Uuid::from_u128(42);
        let target = NotificationTarget::Alarm {
            alarm_id,
            task_id: Some(task_id),
        };

        assert!(matches!(
            action_to_command(&target, "done"),
            Some(Command::TaskComplete {
                id: EntityRef::Uuid(id)
            }) if id == task_id
        ));

        assert!(matches!(
            action_to_command(&target, "snooze_5m"),
            Some(Command::AlarmAction {
                id: EntityRef::Uuid(id),
                action: AlarmActionKind::Snooze { ref duration }
            }) if id == alarm_id && duration == "5m"
        ));

        assert!(matches!(
            action_to_command(&target, "dismiss"),
            Some(Command::AlarmAction {
                id: EntityRef::Uuid(id),
                action: AlarmActionKind::Dismiss
            }) if id == alarm_id
        ));

        assert!(action_to_command(&NotificationTarget::FocusEnded, "dismiss").is_none());
    }
}
