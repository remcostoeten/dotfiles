mod service;

use chrono::{DateTime, Local, Utc};
use clap::{Parser, Subcommand};
use todo_ipc::{IpcEndpoint, SyncClient as Client};
use todo_protocol::*;

#[derive(Debug, Parser)]
#[command(name = "todo", about = "todo v2 — fast local-first task & alarm CLI")]
struct Cli {
    /// Override daemon IPC socket / Named Pipe endpoint
    #[arg(long, global = true)]
    socket: Option<String>,

    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Add a new task
    Add {
        /// Task description
        #[arg(required = true)]
        text: Vec<String>,
        /// Due time (e.g. 30m, 15:30, tomorrow 9:00)
        #[arg(long)]
        due: Option<String>,
        /// Priority: none, low, medium, high
        #[arg(long, default_value = "none")]
        priority: String,
        /// Mark as an epic
        #[arg(long)]
        epic: bool,
        /// Nest under a parent task ID
        #[arg(long)]
        under: Option<String>,
        /// Place in the Later lane
        #[arg(long)]
        later: bool,
        /// Target a specific board
        #[arg(long)]
        board: Option<String>,
        /// Keep off the active board
        #[arg(long)]
        off_board: bool,
        /// Alert sound (default, none, or path)
        #[arg(long)]
        sound: Option<String>,
        /// Shell command to run when the due reminder fires
        #[arg(long)]
        run: Option<String>,
        /// Working directory for --run (use `pwd` for current directory)
        #[arg(long)]
        cwd: Option<String>,
    },

    /// List tasks (active board by default)
    #[command(alias = "ls")]
    List {
        /// Include completed tasks
        #[arg(long)]
        all: bool,
        /// Ignore active board filter
        #[arg(long)]
        all_boards: bool,
        /// Filter to a specific board
        #[arg(long)]
        board: Option<String>,
    },

    /// Mark a task as completed
    Done { id: String },

    /// Edit a task description
    Edit {
        id: String,
        #[arg(required = true)]
        text: Vec<String>,
    },

    /// Remove a task (moves to archive / undoable)
    #[command(alias = "delete")]
    Rm { id: String },

    /// Snooze a task's due date and reminder
    Snooze {
        id: String,
        #[arg(required = true)]
        until: Vec<String>,
    },

    /// Undo the last undoable mutation
    Undo,

    /// Manage boards
    Board {
        #[command(subcommand)]
        action: Option<BoardCmd>,
    },

    /// Start or stop a timed focus session
    Focus {
        /// Duration (e.g. 25m, 90m) or `stop`
        duration_or_stop: String,
        /// Optional focus session name
        name: Vec<String>,
    },

    /// Start a countdown timer
    Timer {
        /// Duration (e.g. 25m, 1h30m, 45s)
        duration: String,
        /// Optional label
        label: Vec<String>,
        /// Alert sound
        #[arg(long)]
        sound: Option<String>,
        /// Shell command to run when timer fires
        #[arg(long)]
        run: Option<String>,
        /// Working directory for --run (`pwd` captures current directory)
        #[arg(long)]
        cwd: Option<String>,
    },

    /// Schedule an alarm for a specific time
    Alarm {
        /// When to fire (e.g. 15:30, tomorrow 7:15, 3pm)
        at: String,
        /// Optional label
        label: Vec<String>,
        /// Alert sound
        #[arg(long)]
        sound: Option<String>,
        /// Shell command to run when alarm fires
        #[arg(long)]
        run: Option<String>,
        /// Working directory for --run (`pwd` captures current directory)
        #[arg(long)]
        cwd: Option<String>,
    },

    /// List active alarms, timers, and reminders
    Alarms {
        /// Include dismissed alarms
        #[arg(long)]
        all: bool,
    },

    /// Dismiss an alarm or timer
    Dismiss { id: String },

    /// Pause an armed timer or alarm
    Pause { id: String },

    /// Resume a paused timer or alarm
    Resume { id: String },

    /// Snooze a ringing/armed alarm or timer
    AlarmSnooze { id: String, duration: String },

    /// Print shared status summary (or live NDJSON stream for Waybar/scripts)
    Status {
        /// Output compact JSON
        #[arg(long)]
        json: bool,
        /// Stream live events from todod as NDJSON
        #[arg(long)]
        stream: bool,
    },

    /// Manage background daemon & tray services (OS- and init-system agnostic)
    Daemon {
        #[command(subcommand)]
        action: Option<DaemonCmd>,
    },

    /// Inspect daemon health, service installation, paths, and platform capabilities
    Doctor,
}

#[derive(Debug, Subcommand)]
enum DaemonCmd {
    /// Install & enable user background service (and optional graphical tray autostart)
    Install {
        /// Also install the graphical system tray service / autostart entry
        #[arg(long)]
        with_tray: bool,
        /// Print generated service files without writing or enabling them
        #[arg(long)]
        dry_run: bool,
    },
    /// Disable and remove installed user services
    Uninstall {
        /// Also remove the graphical system tray service / autostart entry
        #[arg(long)]
        with_tray: bool,
    },
    /// Start todod (and optionally todo-tray)
    Start {
        /// Also start todo-tray
        #[arg(long)]
        with_tray: bool,
    },
    /// Stop todod (and optionally todo-tray)
    Stop {
        /// Also stop todo-tray
        #[arg(long)]
        with_tray: bool,
    },
    /// Show service installation & runtime status
    Status,
}

#[derive(Debug, Subcommand)]
enum BoardCmd {
    /// List boards
    List,
    /// Create a board (and activate by default)
    New {
        name: String,
        #[arg(long)]
        no_activate: bool,
    },
    /// Activate a board
    Use { name: String },
    /// Deactivate the active board
    Off,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let sock = cli
        .socket
        .map(IpcEndpoint::from_raw)
        .unwrap_or_else(todo_ipc::default_endpoint);

    let command = match cli.command {
        Some(c) => c,
        None => CliCommand::List {
            all: false,
            all_boards: false,
            board: None,
        },
    };

    match command {
        CliCommand::Daemon { action } => match action.unwrap_or(DaemonCmd::Status) {
            DaemonCmd::Install { with_tray, dry_run } => service::install(with_tray, dry_run),
            DaemonCmd::Uninstall { with_tray } => service::uninstall(with_tray),
            DaemonCmd::Start { with_tray } => service::start(&sock, with_tray),
            DaemonCmd::Stop { with_tray } => service::stop(&sock, with_tray),
            DaemonCmd::Status => service::status(&sock),
        },

        CliCommand::Doctor => {
            let caps = service::inspect_capabilities();
            let running = service::query_running_daemon(&sock);
            let default_db = todo_ipc::db_path();

            println!("platform: {} ({})", caps.os, caps.backend.label());
            println!("session:  {}", caps.session_kind);
            if let Some(dbus) = caps.dbus_session {
                println!(
                    "dbus:     {}",
                    if dbus {
                        "available (notifications & tray supported)"
                    } else {
                        "unavailable (headless no-op mode)"
                    }
                );
            }
            println!(
                "service:  daemon={}  tray={}",
                if caps.service.daemon_installed {
                    "installed"
                } else {
                    "not installed"
                },
                if caps.service.tray_installed {
                    "installed"
                } else {
                    "not installed"
                }
            );
            println!(
                "binaries: todod={}  todo-tray={}",
                caps.todod_bin.display(),
                caps.tray_bin.display()
            );

            match running {
                Some(info) => {
                    println!("todod:    running (pid {})", info.pid);
                    println!("protocol: v{}", info.protocol_version);
                    println!("ipc:      {}", info.socket_path);
                    println!("db:       {}", info.db_path);
                    println!("uptime:   {}s", info.uptime_secs);
                    println!("seq:      {}", info.seq);
                    println!(
                        "wakeup:   {}",
                        info.next_wakeup_at
                            .map(fmt_local)
                            .unwrap_or_else(|| "idle (no armed timers)".into())
                    );
                }
                None => {
                    println!("todod:    stopped");
                    println!("ipc:      {sock}");
                    println!(
                        "db:       {} ({})",
                        default_db.display(),
                        if default_db.exists() {
                            "exists"
                        } else {
                            "not initialized yet"
                        }
                    );
                }
            }
            Ok(())
        }

        CliCommand::Status { json, stream } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            if stream {
                return c.subscribe_stream(|msg| {
                    if let Ok(line) = serde_json::to_string(&msg) {
                        println!("{line}");
                    }
                });
            }
            let resp = c.send(RequestEnvelope::query(0, Query::StatusSummary))?;
            let QueryResult::StatusSummary(summary) = unwrap_query(resp)? else {
                return Err("unexpected response".into());
            };
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
                );
            } else {
                print_status(&summary);
            }
            Ok(())
        }

        CliCommand::Add {
            text,
            due,
            priority,
            epic,
            under,
            later,
            board,
            off_board,
            sound,
            run,
            cwd,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let cmd = Command::TaskCreate {
                text: text.join(" "),
                parent: under.as_deref().map(EntityRef::parse).transpose()?,
                is_epic: epic,
                priority: Priority::parse(&priority)?,
                due,
                repeat: None,
                board,
                lane: if later { Lane::Later } else { Lane::Now },
                off_board,
                sound,
                on_fire: build_hook(run, cwd)?,
            };
            let resp = c.send(RequestEnvelope::command(0, cmd))?;
            let CommandResult::TaskCreated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            print!("added #{} {}", task.short_id, task.text);
            if let Some(d) = task.due_at {
                print!(" (due {})", fmt_local(d));
            }
            println!();
            Ok(())
        }

        CliCommand::List {
            all,
            all_boards,
            board,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::TaskList {
                    include_completed: all,
                    include_hidden: false,
                    board,
                    all_boards,
                },
            ))?;
            let QueryResult::TaskList {
                tasks,
                active_board,
            } = unwrap_query(resp)?
            else {
                return Err("unexpected response".into());
            };

            if let Some(b) = active_board
                && !all_boards
            {
                println!("Board: {b}");
            }
            if tasks.is_empty() {
                println!("No tasks.");
                return Ok(());
            }
            for t in tasks {
                let mark = match t.status {
                    TaskStatus::Completed => "[x]",
                    TaskStatus::Pending => "[ ]",
                    TaskStatus::Removed => "[-]",
                };
                let lane_tag = if t.lane == Lane::Later { " (later)" } else { "" };
                let prio_tag = match t.priority {
                    Priority::High => " !high",
                    Priority::Medium => " !med",
                    Priority::Low => " !low",
                    Priority::None => "",
                };
                let due_tag = t
                    .due_at
                    .map(|d| format!(" [due {}]", fmt_local(d)))
                    .unwrap_or_default();
                println!(
                    "{mark} #{:<3} {}{prio_tag}{lane_tag}{due_tag}",
                    t.short_id, t.text
                );
            }
            Ok(())
        }

        CliCommand::Done { id } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskComplete {
                    id: EntityRef::parse(&id)?,
                },
            ))?;
            let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("completed #{} {}", task.short_id, task.text);
            Ok(())
        }

        CliCommand::Edit { id, text } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskEdit {
                    id: EntityRef::parse(&id)?,
                    text: text.join(" "),
                },
            ))?;
            let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("updated #{} {}", task.short_id, task.text);
            Ok(())
        }

        CliCommand::Rm { id } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskDelete {
                    id: EntityRef::parse(&id)?,
                },
            ))?;
            let CommandResult::TaskDeleted { short_id, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("removed #{short_id}");
            Ok(())
        }

        CliCommand::Snooze { id, until } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskSnooze {
                    id: EntityRef::parse(&id)?,
                    until: until.join(" "),
                },
            ))?;
            let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!(
                "snoozed #{} -> {}",
                task.short_id,
                task.due_at.map(fmt_local).unwrap_or_default()
            );
            Ok(())
        }

        CliCommand::Undo => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(0, Command::Undo))?;
            let CommandResult::Undone { description, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("{description}");
            Ok(())
        }

        CliCommand::Board { action } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            match action.unwrap_or(BoardCmd::List) {
                BoardCmd::List => {
                    let resp = c.send(RequestEnvelope::query(0, Query::BoardList))?;
                    let QueryResult::BoardList { boards } = unwrap_query(resp)? else {
                        return Err("unexpected response".into());
                    };
                    if boards.is_empty() {
                        println!("No boards.");
                    } else {
                        for b in boards {
                            let star = if b.is_active { "*" } else { " " };
                            println!("{star} {} ({} pending)", b.name, b.pending_count);
                        }
                    }
                }
                BoardCmd::New { name, no_activate } => {
                    let resp = c.send(RequestEnvelope::command(
                        0,
                        Command::BoardCreate {
                            name,
                            activate: !no_activate,
                        },
                    ))?;
                    let CommandResult::BoardUpdated { board, .. } = unwrap_command(resp)? else {
                        return Err("unexpected response".into());
                    };
                    if let Some(b) = board {
                        println!("created board '{}'", b.name);
                    }
                }
                BoardCmd::Use { name } => {
                    let resp = c.send(RequestEnvelope::command(
                        0,
                        Command::BoardUse { name: Some(name) },
                    ))?;
                    let CommandResult::BoardUpdated { board, .. } = unwrap_command(resp)? else {
                        return Err("unexpected response".into());
                    };
                    if let Some(b) = board {
                        println!("active board: {}", b.name);
                    }
                }
                BoardCmd::Off => {
                    c.send(RequestEnvelope::command(
                        0,
                        Command::BoardUse { name: None },
                    ))?;
                    println!("active board cleared");
                }
            }
            Ok(())
        }

        CliCommand::Focus {
            duration_or_stop,
            name,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            if duration_or_stop.eq_ignore_ascii_case("stop") {
                unwrap_command(c.send(RequestEnvelope::command(0, Command::FocusStop))?)?;
                println!("focus session stopped");
                return Ok(());
            }
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::FocusStart {
                    duration: duration_or_stop,
                    name: if name.is_empty() {
                        None
                    } else {
                        Some(name.join(" "))
                    },
                    group_epic: false,
                },
            ))?;
            let CommandResult::FocusUpdated { focus, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            if let Some(f) = focus {
                println!("focus '{}' until {}", f.name, fmt_local(f.ends_at));
            }
            Ok(())
        }

        CliCommand::Timer {
            duration,
            label,
            sound,
            run,
            cwd,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TimerStart {
                    duration,
                    label: if label.is_empty() {
                        None
                    } else {
                        Some(label.join(" "))
                    },
                    sound,
                    on_fire: build_hook(run, cwd)?,
                },
            ))?;
            let CommandResult::AlarmUpdated { alarm, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!(
                "timer #{} '{}' fires at {}",
                alarm.short_id,
                alarm.label,
                alarm.fires_at.map(fmt_local).unwrap_or_default()
            );
            Ok(())
        }

        CliCommand::Alarm {
            at,
            label,
            sound,
            run,
            cwd,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::AlarmCreate {
                    at,
                    label: if label.is_empty() {
                        None
                    } else {
                        Some(label.join(" "))
                    },
                    repeat: None,
                    sound,
                    on_fire: build_hook(run, cwd)?,
                },
            ))?;
            let CommandResult::AlarmUpdated { alarm, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!(
                "alarm #{} '{}' fires at {}",
                alarm.short_id,
                alarm.label,
                alarm.fires_at.map(fmt_local).unwrap_or_default()
            );
            Ok(())
        }

        CliCommand::Alarms { all } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::AlarmsList {
                    include_dismissed: all,
                },
            ))?;
            let QueryResult::AlarmsList { alarms } = unwrap_query(resp)? else {
                return Err("unexpected response".into());
            };
            if alarms.is_empty() {
                println!("No active alarms or timers.");
                return Ok(());
            }
            for a in alarms {
                let when = match (a.status, a.fires_at, a.remaining_ms) {
                    (AlarmStatus::Paused, _, Some(ms)) => format!("paused ({}s left)", ms / 1000),
                    (_, Some(dt), _) => fmt_local(dt),
                    _ => "-".into(),
                };
                let hook = a
                    .on_fire
                    .as_ref()
                    .map(|h| format!(" [run: {}]", h.command))
                    .unwrap_or_default();
                println!(
                    "#{:<3} [{:<8}] {:<8} {} — {}{hook}",
                    a.short_id,
                    a.kind.as_str(),
                    a.status.as_str(),
                    when,
                    a.label
                );
            }
            Ok(())
        }

        CliCommand::Dismiss { id } => {
            alarm_action(&sock, &id, AlarmActionKind::Dismiss, "dismissed")
        }
        CliCommand::Pause { id } => alarm_action(&sock, &id, AlarmActionKind::Pause, "paused"),
        CliCommand::Resume { id } => alarm_action(&sock, &id, AlarmActionKind::Resume, "resumed"),
        CliCommand::AlarmSnooze { id, duration } => {
            alarm_action(&sock, &id, AlarmActionKind::Snooze { duration }, "snoozed")
        }
    }
}

fn alarm_action(
    sock: &IpcEndpoint,
    id: &str,
    action: AlarmActionKind,
    verb: &str,
) -> Result<(), String> {
    let mut c = Client::connect_or_spawn(sock, true)?;
    let resp = c.send(RequestEnvelope::command(
        0,
        Command::AlarmAction {
            id: EntityRef::parse(id)?,
            action,
        },
    ))?;
    let CommandResult::AlarmUpdated { alarm, .. } = unwrap_command(resp)? else {
        return Err("unexpected response".into());
    };
    println!("{verb} #{} '{}'", alarm.short_id, alarm.label);
    Ok(())
}

fn build_hook(run: Option<String>, cwd: Option<String>) -> Result<Option<HookSpec>, String> {
    let Some(command) = run else {
        return Ok(None);
    };
    let resolved_cwd = match cwd.as_deref() {
        Some("pwd") => Some(
            std::env::current_dir()
                .map_err(|e| e.to_string())?
                .display()
                .to_string(),
        ),
        Some(other) => Some(other.to_string()),
        None => None,
    };
    Ok(Some(HookSpec {
        command,
        cwd: resolved_cwd,
    }))
}

fn unwrap_command(resp: ResponseEnvelope) -> Result<CommandResult, String> {
    if !resp.ok {
        let err = resp
            .error
            .map(|e| format!("{}: {}", e.code, e.message))
            .unwrap_or_else(|| "unknown error".into());
        return Err(err);
    }
    match resp.result {
        Some(ResponsePayload::Command(c)) => Ok(c),
        _ => Err("unexpected payload from daemon".into()),
    }
}

fn unwrap_query(resp: ResponseEnvelope) -> Result<QueryResult, String> {
    if !resp.ok {
        let err = resp
            .error
            .map(|e| format!("{}: {}", e.code, e.message))
            .unwrap_or_else(|| "unknown error".into());
        return Err(err);
    }
    match resp.result {
        Some(ResponsePayload::Query(q)) => Ok(q),
        _ => Err("unexpected payload from daemon".into()),
    }
}

fn print_status(s: &StatusSummary) {
    println!(
        "seq={}  pending={}  overdue={}  board={}",
        s.seq,
        s.pending_count,
        s.overdue_count,
        s.active_board.as_deref().unwrap_or("none")
    );
    if let Some(ref f) = s.active_focus {
        println!("focus: '{}' until {}", f.name, fmt_local(f.ends_at));
    }
    for a in &s.ringing_alarms {
        println!("RINGING: #{} {}", a.short_id, a.label);
    }
    if let Some(ref a) = s.next_alarm {
        println!(
            "next: #{} {} ({})",
            a.short_id,
            a.label,
            a.fires_at.map(fmt_local).unwrap_or_default()
        );
    }
}

fn fmt_local(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string()
}
