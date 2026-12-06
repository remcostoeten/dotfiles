use chrono::{DateTime, Utc};
use todo_protocol::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisualState {
    Offline,
    Idle,
    Active,
    Overdue,
    Ringing,
}

impl TrayVisualState {
    /// On macOS `NSStatusBar`, render monochrome template icons for calm states so AppKit
    /// adapts automatically to light/dark menu bars & wallpaper tinting, switching to a
    /// colored accent icon only when overdue or ringing.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn uses_template(self) -> bool {
        matches!(self, Self::Offline | Self::Idle | Self::Active)
    }
}

/// Live client-side state held by the tray; updated from `todod` events.
#[derive(Debug, Clone, Default)]
pub struct TraySnapshot {
    pub connected: bool,
    pub summary: Option<StatusSummary>,
}

/// Actions triggered by clicking an item in any OS tray menu (Linux, macOS, Windows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    SendCommand(TrayCommand),
    OpenApp,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    TaskComplete(EntityRef),
    AlarmDismiss(EntityRef),
    AlarmSnooze { id: EntityRef, duration: String },
    AlarmPause(EntityRef),
    AlarmResume(EntityRef),
    TimerStart { duration: String, label: String },
    FocusStart { duration: String, name: String },
    FocusExtend { duration: String },
    FocusStop,
    BoardUse(Option<String>),
    Undo,
}

impl TrayCommand {
    pub fn into_protocol(self) -> Command {
        match self {
            Self::TaskComplete(id) => Command::TaskComplete { id },
            Self::AlarmDismiss(id) => Command::AlarmAction {
                id,
                action: AlarmActionKind::Dismiss,
            },
            Self::AlarmSnooze { id, duration } => Command::AlarmAction {
                id,
                action: AlarmActionKind::Snooze { duration },
            },
            Self::AlarmPause(id) => Command::AlarmAction {
                id,
                action: AlarmActionKind::Pause,
            },
            Self::AlarmResume(id) => Command::AlarmAction {
                id,
                action: AlarmActionKind::Resume,
            },
            Self::TimerStart { duration, label } => Command::TimerStart {
                duration,
                label: Some(label),
                sound: None,
                on_fire: None,
            },
            Self::FocusStart { duration, name } => Command::FocusStart {
                duration,
                name: Some(name),
                group_epic: false,
            },
            Self::FocusExtend { duration } => Command::FocusExtend { duration },
            Self::FocusStop => Command::FocusStop,
            Self::BoardUse(name) => Command::BoardUse { name },
            Self::Undo => Command::Undo,
        }
    }
}

/// Pure OS-agnostic representation of the tray menu & chrome.
#[derive(Debug, Clone)]
pub struct TrayViewModel {
    pub visual_state: TrayVisualState,
    /// Short bar text (shown on macOS Menu Bar / Waybar / SNI label when active).
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub bar_label: Option<String>,
    pub tooltip_title: String,
    pub tooltip_body: String,
    pub items: Vec<TrayMenuEntry>,
}

#[derive(Debug, Clone)]
pub enum TrayMenuEntry {
    Header(String),
    Action {
        label: String,
        action: TrayAction,
    },
    CheckItem {
        label: String,
        checked: bool,
        action: TrayAction,
    },
    Submenu {
        label: String,
        items: Vec<TrayMenuEntry>,
    },
    Separator,
}

impl TraySnapshot {
    pub fn build_view(&self, now: DateTime<Utc>) -> TrayViewModel {
        let Some(ref s) = self.summary else {
            return TrayViewModel {
                visual_state: TrayVisualState::Offline,
                bar_label: None,
                tooltip_title: "todo — daemon offline".into(),
                tooltip_body: "Waiting for todod to connect…".into(),
                items: vec![
                    TrayMenuEntry::Header("todod offline (reconnecting…)".into()),
                    TrayMenuEntry::Separator,
                    TrayMenuEntry::Action {
                        label: "Open App".into(),
                        action: TrayAction::OpenApp,
                    },
                    TrayMenuEntry::Action {
                        label: "Quit Tray".into(),
                        action: TrayAction::Quit,
                    },
                ],
            };
        };

        let visual_state = if !self.connected {
            TrayVisualState::Offline
        } else if !s.ringing_alarms.is_empty() {
            TrayVisualState::Ringing
        } else if s.overdue_count > 0 {
            TrayVisualState::Overdue
        } else if s.active_focus.is_some() || s.next_alarm.is_some() {
            TrayVisualState::Active
        } else {
            TrayVisualState::Idle
        };

        // Compact live label for macOS menu bar / SNI label
        let bar_label = if let Some(ringing) = s.ringing_alarms.first() {
            Some(format!("! {}", truncate(&ringing.label, 18)))
        } else if let Some(ref focus) = s.active_focus {
            let rem = fmt_remaining((focus.ends_at - now).num_seconds());
            Some(format!("{rem} {}", truncate(&focus.name, 14)))
        } else if let Some(ref next) = s.next_alarm {
            next.fires_at.map(|f| fmt_remaining((f - now).num_seconds()))
        } else {
            None
        };

        let tooltip_title = match visual_state {
            TrayVisualState::Offline => "todo — offline".into(),
            TrayVisualState::Ringing => format!(
                "ALARM: {}",
                s.ringing_alarms
                    .first()
                    .map(|a| a.label.as_str())
                    .unwrap_or("ringing")
            ),
            TrayVisualState::Overdue => format!("todo — {} overdue", s.overdue_count),
            TrayVisualState::Active => {
                if let Some(ref f) = s.active_focus {
                    format!(
                        "Focus: {} ({})",
                        f.name,
                        fmt_remaining((f.ends_at - now).num_seconds())
                    )
                } else if let Some(ref a) = s.next_alarm {
                    let rem = a
                        .fires_at
                        .map(|t| fmt_remaining((t - now).num_seconds()))
                        .unwrap_or_default();
                    format!("Next: {} ({rem})", a.label)
                } else {
                    "todo".into()
                }
            }
            TrayVisualState::Idle => format!("todo — {} pending", s.pending_count),
        };

        let mut body_parts = vec![format!("{} pending", s.pending_count)];
        if s.overdue_count > 0 {
            body_parts.push(format!("{} overdue", s.overdue_count));
        }
        if let Some(ref b) = s.active_board {
            body_parts.push(format!("board: {b}"));
        }
        let tooltip_body = body_parts.join(" · ");

        let mut items = Vec::new();

        // 1. Ringing alarms (top priority!)
        if !s.ringing_alarms.is_empty() {
            for a in &s.ringing_alarms {
                items.push(TrayMenuEntry::Header(format!(
                    "🔔 RINGING: {}",
                    truncate(&a.label, 34)
                )));
                items.push(TrayMenuEntry::Action {
                    label: format!("  Dismiss '{}'", truncate(&a.label, 24)),
                    action: TrayAction::SendCommand(TrayCommand::AlarmDismiss(EntityRef::Uuid(
                        a.id,
                    ))),
                });
                items.push(TrayMenuEntry::Action {
                    label: "  Snooze +5m".into(),
                    action: TrayAction::SendCommand(TrayCommand::AlarmSnooze {
                        id: EntityRef::Uuid(a.id),
                        duration: "5m".into(),
                    }),
                });
                items.push(TrayMenuEntry::Action {
                    label: "  Snooze +15m".into(),
                    action: TrayAction::SendCommand(TrayCommand::AlarmSnooze {
                        id: EntityRef::Uuid(a.id),
                        duration: "15m".into(),
                    }),
                });
            }
            items.push(TrayMenuEntry::Separator);
        }

        // 2. Active Focus session
        if let Some(ref focus) = s.active_focus {
            let rem = fmt_remaining((focus.ends_at - now).num_seconds());
            items.push(TrayMenuEntry::Header(format!(
                "🎯 Focus: {} ({rem} left)",
                truncate(&focus.name, 26)
            )));
            items.push(TrayMenuEntry::Action {
                label: "  Extend +15m".into(),
                action: TrayAction::SendCommand(TrayCommand::FocusExtend {
                    duration: "15m".into(),
                }),
            });
            items.push(TrayMenuEntry::Action {
                label: "  Stop Focus".into(),
                action: TrayAction::SendCommand(TrayCommand::FocusStop),
            });
            items.push(TrayMenuEntry::Separator);
        }

        // 3. Next armed timer / alarm
        if let Some(ref next) = s.next_alarm {
            let rem = next
                .fires_at
                .map(|t| fmt_remaining((t - now).num_seconds()))
                .unwrap_or_else(|| "soon".into());
            items.push(TrayMenuEntry::Header(format!(
                "⏱ {} — {rem}",
                truncate(&next.label, 28)
            )));
            items.push(TrayMenuEntry::Action {
                label: "  Pause".into(),
                action: TrayAction::SendCommand(TrayCommand::AlarmPause(EntityRef::Uuid(next.id))),
            });
            items.push(TrayMenuEntry::Action {
                label: "  Dismiss".into(),
                action: TrayAction::SendCommand(TrayCommand::AlarmDismiss(EntityRef::Uuid(
                    next.id,
                ))),
            });
            items.push(TrayMenuEntry::Separator);
        }

        // 4. Paused timers
        if !s.paused_alarms.is_empty() {
            for p in &s.paused_alarms {
                let rem = fmt_remaining(p.remaining_ms.unwrap_or(0) / 1000);
                items.push(TrayMenuEntry::Action {
                    label: format!("▶ Resume '{}' ({rem})", truncate(&p.label, 24)),
                    action: TrayAction::SendCommand(TrayCommand::AlarmResume(EntityRef::Uuid(
                        p.id,
                    ))),
                });
            }
            items.push(TrayMenuEntry::Separator);
        }

        // 5. Top Now tasks (1-click Done)
        let now_header = match &s.active_board {
            Some(b) => format!("Now ({b}) — click to complete"),
            None => "Now — click to complete".into(),
        };
        items.push(TrayMenuEntry::Header(now_header));
        if s.now_tasks.is_empty() {
            items.push(TrayMenuEntry::Header("  (no pending tasks)".into()));
        } else {
            for t in &s.now_tasks {
                let prio = match t.priority {
                    Priority::High => "!",
                    Priority::Medium => "•",
                    _ => "",
                };
                items.push(TrayMenuEntry::Action {
                    label: format!("☐ #{}{} {}", t.short_id, prio, truncate(&t.text, 34)),
                    action: TrayAction::SendCommand(TrayCommand::TaskComplete(EntityRef::Uuid(
                        t.id,
                    ))),
                });
            }
        }
        items.push(TrayMenuEntry::Separator);

        // 6. Quick timers & focus presets
        items.push(TrayMenuEntry::Submenu {
            label: "Quick Timer / Focus".into(),
            items: vec![
                TrayMenuEntry::Action {
                    label: "⏱ 5m Break".into(),
                    action: TrayAction::SendCommand(TrayCommand::TimerStart {
                        duration: "5m".into(),
                        label: "Break".into(),
                    }),
                },
                TrayMenuEntry::Action {
                    label: "⏱ 15m Timer".into(),
                    action: TrayAction::SendCommand(TrayCommand::TimerStart {
                        duration: "15m".into(),
                        label: "15m Timer".into(),
                    }),
                },
                TrayMenuEntry::Action {
                    label: "⏱ 25m Pomodoro".into(),
                    action: TrayAction::SendCommand(TrayCommand::TimerStart {
                        duration: "25m".into(),
                        label: "Pomodoro".into(),
                    }),
                },
                TrayMenuEntry::Separator,
                TrayMenuEntry::Action {
                    label: "🎯 45m Focus Session".into(),
                    action: TrayAction::SendCommand(TrayCommand::FocusStart {
                        duration: "45m".into(),
                        name: "Deep Work".into(),
                    }),
                },
                TrayMenuEntry::Action {
                    label: "🎯 90m Focus Session".into(),
                    action: TrayAction::SendCommand(TrayCommand::FocusStart {
                        duration: "90m".into(),
                        name: "Deep Work".into(),
                    }),
                },
            ],
        });

        // 7. Board switcher
        if !s.boards.is_empty() {
            let mut board_items: Vec<TrayMenuEntry> = s
                .boards
                .iter()
                .map(|b| TrayMenuEntry::CheckItem {
                    label: b.clone(),
                    checked: s.active_board.as_deref() == Some(b.as_str()),
                    action: TrayAction::SendCommand(TrayCommand::BoardUse(Some(b.clone()))),
                })
                .collect();
            board_items.push(TrayMenuEntry::Separator);
            board_items.push(TrayMenuEntry::CheckItem {
                label: "All tasks (no active board)".into(),
                checked: s.active_board.is_none(),
                action: TrayAction::SendCommand(TrayCommand::BoardUse(None)),
            });
            items.push(TrayMenuEntry::Submenu {
                label: format!(
                    "Boards ({})",
                    s.active_board.as_deref().unwrap_or("all")
                ),
                items: board_items,
            });
        }

        // 8. Undo, Open App & Quit
        items.push(TrayMenuEntry::Action {
            label: "Undo last action".into(),
            action: TrayAction::SendCommand(TrayCommand::Undo),
        });
        items.push(TrayMenuEntry::Action {
            label: "Open App".into(),
            action: TrayAction::OpenApp,
        });
        items.push(TrayMenuEntry::Separator);
        items.push(TrayMenuEntry::Header(if self.connected {
            format!("todod online · seq {}", s.seq)
        } else {
            "todod reconnecting…".into()
        }));
        items.push(TrayMenuEntry::Action {
            label: "Quit Tray".into(),
            action: TrayAction::Quit,
        });

        TrayViewModel {
            visual_state,
            bar_label,
            tooltip_title,
            tooltip_body,
            items,
        }
    }

    /// True ONLY when connected and an active focus session or armed timer countdown is visible.
    /// When false, the tray runs at 0% CPU with zero periodic wakeups.
    pub fn has_live_countdown(&self) -> bool {
        if !self.connected {
            return false;
        }
        let Some(ref s) = self.summary else {
            return false;
        };
        s.active_focus.is_some() || s.next_alarm.as_ref().is_some_and(|a| a.fires_at.is_some())
    }
}

pub fn fmt_remaining(secs: i64) -> String {
    if secs <= 0 {
        return "00:00".into();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use uuid::Uuid;

    #[test]
    fn builds_ringing_and_active_view_models() {
        let now = Utc::now();
        let snap = TraySnapshot {
            connected: true,
            summary: Some(StatusSummary {
                seq: 7,
                active_board: Some("work".into()),
                boards: vec!["work".into(), "personal".into()],
                active_focus: Some(FocusView {
                    id: Uuid::now_v7(),
                    name: "Deep Work".into(),
                    started_at: now - Duration::minutes(10),
                    ends_at: now + Duration::minutes(15),
                }),
                next_alarm: None,
                ringing_alarms: vec![],
                paused_alarms: vec![],
                overdue_count: 0,
                pending_count: 2,
                now_tasks: vec![TaskCompact {
                    id: Uuid::now_v7(),
                    short_id: 1,
                    text: "Wire cross-OS tray".into(),
                    priority: Priority::High,
                    due_at: None,
                }],
            }),
        };

        let vm = snap.build_view(now);
        assert_eq!(vm.visual_state, TrayVisualState::Active);
        assert!(vm.bar_label.as_deref().unwrap().contains("15:00"));
        assert!(snap.has_live_countdown());
    }

    #[test]
    fn formats_remaining_durations() {
        assert_eq!(fmt_remaining(-5), "00:00");
        assert_eq!(fmt_remaining(65), "01:05");
        assert_eq!(fmt_remaining(3661), "1:01:01");
    }
}
