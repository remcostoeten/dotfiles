mod service;
mod views;

use chrono::Utc;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use clap_complete::{Shell, generate};
use todo_ipc::{IpcEndpoint, SyncClient as Client};
use todo_protocol::*;
use views::{
    PanelLayout, expand_ids, fmt_local_full, fmt_local_short, format_tree_lines,
    pick_archive_restore, print_panel, render_status_template, split_batch_items,
};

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
    /// Add one or more tasks (comma-separated batch supported)
    Add {
        /// Task description (use commas to add multiple tasks at once unless --no-split is passed)
        #[arg(required = true)]
        text: Vec<String>,
        /// Due time (e.g. 30m, in 2 weeks, 15:30, next fri 14:00, 16 aug)
        #[arg(long)]
        due: Option<String>,
        /// Recurrence rule (daily, weekdays, weekly, monthly, every 2d, every 4h)
        #[arg(long)]
        repeat: Option<String>,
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
        /// Disable comma-separated batch splitting
        #[arg(long)]
        no_split: bool,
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

    /// Add one or more subtasks directly under a parent task
    Sub {
        /// Parent task ID
        parent: String,
        /// Subtask description(s) (comma-separated batch supported)
        #[arg(required = true)]
        text: Vec<String>,
        /// Due time
        #[arg(long)]
        due: Option<String>,
        /// Recurrence rule
        #[arg(long)]
        repeat: Option<String>,
        /// Priority: none, low, medium, high
        #[arg(long, default_value = "none")]
        priority: String,
        /// Place in the Later lane
        #[arg(long)]
        later: bool,
        /// Disable comma-separated batch splitting
        #[arg(long)]
        no_split: bool,
    },

    /// Create a new epic or toggle epic flag on an existing task ID
    Epic {
        /// Existing task ID (e.g. #4) OR text for a new epic
        #[arg(required = true)]
        target: Vec<String>,
        /// Unmark an existing epic
        #[arg(long)]
        off: bool,
        /// Due time (when creating a new epic)
        #[arg(long)]
        due: Option<String>,
        /// Priority (when creating a new epic)
        #[arg(long, default_value = "none")]
        priority: String,
        /// Board name (when creating a new epic)
        #[arg(long)]
        board: Option<String>,
        /// Place in the Later lane (when creating a new epic)
        #[arg(long)]
        later: bool,
    },

    /// List tasks (active board by default)
    #[command(alias = "ls")]
    List {
        /// Include completed tasks
        #[arg(long)]
        all: bool,
        /// Include hidden tasks
        #[arg(long)]
        hidden: bool,
        /// Ignore active board filter
        #[arg(long)]
        all_boards: bool,
        /// Filter to a specific board
        #[arg(long)]
        board: Option<String>,
    },

    /// Display hierarchical task tree with epic [done/total] progress badges
    Tree {
        /// Include completed tasks
        #[arg(long)]
        all: bool,
        /// Include hidden tasks
        #[arg(long)]
        hidden: bool,
        /// Ignore active board filter
        #[arg(long)]
        all_boards: bool,
        /// Filter to a specific board
        #[arg(long)]
        board: Option<String>,
    },

    /// Compact board/lane overview suitable for shell startup
    Panel {
        /// Display boards side-by-side in two columns
        #[arg(long, conflicts_with = "stack")]
        side: bool,
        /// Display boards stacked vertically
        #[arg(long, conflicts_with = "side")]
        stack: bool,
        /// Comma-separated board names to display
        #[arg(long)]
        boards: Option<String>,
        /// Maximum tasks shown per board
        #[arg(long)]
        limit: Option<usize>,
    },

    /// Mark one or more tasks as completed (supports ranges like 1,3-5)
    Done {
        #[arg(required = true)]
        ids: Vec<String>,
    },

    /// Edit a task description
    Edit {
        id: String,
        #[arg(required = true)]
        text: Vec<String>,
    },

    /// Remove one or more tasks (moves to archive; supports ranges like 1,3-5)
    #[command(alias = "delete")]
    Rm {
        #[arg(required = true)]
        ids: Vec<String>,
    },

    /// Restore one or more completed/removed tasks back to pending
    Restore {
        #[arg(required = true)]
        ids: Vec<String>,
    },

    /// Hide one or more tasks from default views
    Hide {
        #[arg(required = true)]
        ids: Vec<String>,
    },

    /// Unhide one or more hidden tasks
    Unhide {
        #[arg(required = true)]
        ids: Vec<String>,
    },

    /// Move a task across parents, boards, or lanes (supports multi-board membership)
    #[command(alias = "move")]
    Mv {
        /// Task ID to move
        id: String,
        /// Reparent under this task ID
        #[arg(long, conflicts_with = "root")]
        under: Option<String>,
        /// Promote to a top-level root task
        #[arg(long)]
        root: bool,
        /// Move exclusively to this board
        #[arg(long)]
        board: Option<String>,
        /// Add membership on an additional board (multi-board)
        #[arg(long)]
        add_board: Option<String>,
        /// Remove membership from a board
        #[arg(long)]
        rm_board: Option<String>,
        /// Move to a lane: now or later
        #[arg(long)]
        lane: Option<String>,
    },

    /// Reorder a task relative to its siblings
    Reorder {
        /// Task ID to reorder
        id: String,
        /// Place before sibling ID
        #[arg(long, conflicts_with_all = ["after", "top", "bottom"])]
        before: Option<String>,
        /// Place after sibling ID
        #[arg(long, conflicts_with_all = ["before", "top", "bottom"])]
        after: Option<String>,
        /// Move to top of sibling list
        #[arg(long, conflicts_with_all = ["before", "after", "bottom"])]
        top: bool,
        /// Move to bottom of sibling list
        #[arg(long, conflicts_with_all = ["before", "after", "top"])]
        bottom: bool,
    },

    /// Snooze one or more tasks' due dates and reminders
    Snooze {
        /// Task ID(s) (e.g. 4 or 1,3-5)
        id: String,
        #[arg(required = true)]
        until: Vec<String>,
    },

    /// Full-text search across tasks (and optionally archive)
    Search {
        /// Search terms (optional if --overdue or --upcoming is set)
        query: Vec<String>,
        /// Include completed and removed tasks
        #[arg(long)]
        archive: bool,
        /// Only show overdue tasks
        #[arg(long)]
        overdue: bool,
        /// Only show upcoming tasks with a due date
        #[arg(long)]
        upcoming: bool,
    },

    /// Inspect archived (completed/removed) tasks with optional inline restore picker
    Archive {
        /// Show only completed tasks
        #[arg(long)]
        done: bool,
        /// Show only removed tasks
        #[arg(long)]
        removed: bool,
        /// Lower bound (e.g. 7d, yesterday, 2026-12-01)
        #[arg(long)]
        since: Option<String>,
        /// Upper bound
        #[arg(long)]
        until: Option<String>,
        /// Maximum entries to return
        #[arg(long)]
        limit: Option<u32>,
        /// Open inline interactive fuzzy filter & restore picker
        #[arg(long)]
        pick: bool,
    },

    /// Undo the last undoable mutation
    Undo,

    /// Redo the last undone mutation
    Redo,

    /// Manage boards
    Board {
        #[command(subcommand)]
        action: Option<BoardCmd>,
    },

    /// Start, extend, or stop a timed focus session
    Focus {
        /// Duration (e.g. 25m, 90m), `extend`, or `stop`
        action: String,
        /// Optional focus session name (or duration when using `extend`)
        args: Vec<String>,
        /// Automatically group tasks created during this focus session into an epic on completion
        #[arg(long)]
        epic: bool,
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
        /// When to fire (e.g. 15:30, tomorrow 7:15, next fri 9:00)
        at: String,
        /// Optional label
        label: Vec<String>,
        /// Recurrence rule (daily, weekdays, weekly, monthly, every 2d)
        #[arg(long)]
        repeat: Option<String>,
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

    /// Print shared status summary, formatted bar output, or live NDJSON stream
    Status {
        /// Output compact JSON
        #[arg(long)]
        json: bool,
        /// Stream live events from todod (NDJSON, or formatted lines when combined with --format)
        #[arg(long)]
        stream: bool,
        /// Universal status bar template: {pending} {overdue} {board} {focus} {focus_rem} {next} {next_rem} {ringing} {state} {seq}
        #[arg(long)]
        format: Option<String>,
    },

    /// Manage centralized configuration stored by todod
    Config {
        #[command(subcommand)]
        action: Option<ConfigCmd>,
    },

    /// Manage learned CLI command typo corrections
    Typos {
        #[command(subcommand)]
        action: Option<TyposCmd>,
    },

    /// Generate shell completion scripts (bash, zsh, fish, powershell, elvish)
    Completions {
        /// Target shell
        shell: CompletionShell,
    },

    /// Manage background daemon & tray services (OS- and init-system agnostic)
    Daemon {
        #[command(subcommand)]
        action: Option<DaemonCmd>,
    },

    /// Inspect daemon health, service installation, paths, and platform capabilities
    Doctor,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    Powershell,
    Elvish,
}

impl From<CompletionShell> for Shell {
    fn from(value: CompletionShell) -> Self {
        match value {
            CompletionShell::Bash => Shell::Bash,
            CompletionShell::Zsh => Shell::Zsh,
            CompletionShell::Fish => Shell::Fish,
            CompletionShell::Powershell => Shell::PowerShell,
            CompletionShell::Elvish => Shell::Elvish,
        }
    }
}

#[derive(Debug, Subcommand)]
enum ConfigCmd {
    /// List all config entries
    List,
    /// Read a config key
    Get { key: String },
    /// Set a config key
    Set { key: String, value: String },
    /// Delete a config key
    Unset { key: String },
}

#[derive(Debug, Subcommand)]
enum TyposCmd {
    /// List learned typo mappings
    List,
    /// Teach a typo mapping (e.g. `todo typos add ad add`)
    Add { from: String, to: String },
    /// Remove a typo mapping
    Rm { from: String },
}

#[derive(Debug, Subcommand)]
enum DaemonCmd {
    /// Install & enable user background service (and optional graphical tray autostart)
    Install {
        /// Also install the graphical system tray service / autostart entry
        #[arg(long)]
        with_tray: bool,
        /// Enable HTTP/WebSocket transport on the installed daemon (defaults to 127.0.0.1:4193)
        #[arg(long, num_args = 0..=1, default_missing_value = "127.0.0.1:4193")]
        http: Option<String>,
        /// Optional static Web UI directory served on `/` when `--http` is enabled
        #[arg(long)]
        static_dir: Option<std::path::PathBuf>,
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
        /// Enable HTTP/WebSocket transport when starting detached (defaults to 127.0.0.1:4193)
        #[arg(long, num_args = 0..=1, default_missing_value = "127.0.0.1:4193")]
        http: Option<String>,
        /// Optional static Web UI directory served on `/`
        #[arg(long)]
        static_dir: Option<std::path::PathBuf>,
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

/// Parses CLI arguments with zero-friction fallback:
/// 1. Standard `Cli::try_parse_from`.
/// 2. If `InvalidSubcommand`, consults learned typos (`todod` `Query::TypoList`).
/// 3. Otherwise treats unknown positional text as bare task creation (`todo add ...`).
fn parse_cli_with_fallbacks() -> Result<Cli, String> {
    let raw_args: Vec<String> = std::env::args().collect();
    match Cli::try_parse_from(&raw_args) {
        Ok(cli) => Ok(cli),
        Err(err) if err.kind() == ErrorKind::InvalidSubcommand => {
            let (sock_opt, cmd_idx) = extract_socket_and_first_positional(&raw_args);
            let Some(idx) = cmd_idx else {
                err.exit();
            };

            let token = raw_args[idx].clone();
            // Try learned typo resolution first (best-effort; never blocks if daemon unreachable).
            if let Some(corrected) = lookup_learned_typo(sock_opt.as_deref(), &token) {
                let mut rewritten = raw_args.clone();
                rewritten[idx] = corrected.clone();
                if let Ok(cli) = Cli::try_parse_from(&rewritten) {
                    eprintln!("typo: '{token}' -> '{corrected}'");
                    return Ok(cli);
                }
            }

            // Fall back to bare task creation: `todo Buy milk, walk dog`.
            let mut rewritten = Vec::with_capacity(raw_args.len() + 1);
            rewritten.extend_from_slice(&raw_args[..idx]);
            rewritten.push("add".into());
            rewritten.extend_from_slice(&raw_args[idx..]);
            Cli::try_parse_from(&rewritten).map_err(|e| e.to_string())
        }
        Err(err) => err.exit(),
    }
}

fn extract_socket_and_first_positional(args: &[String]) -> (Option<String>, Option<usize>) {
    let mut sock = None;
    let mut i = 1usize;
    while i < args.len() {
        if args[i] == "--socket" {
            if i + 1 < args.len() {
                sock = Some(args[i + 1].clone());
                i += 2;
                continue;
            }
            break;
        }
        if let Some(val) = args[i].strip_prefix("--socket=") {
            sock = Some(val.to_string());
            i += 1;
            continue;
        }
        if args[i].starts_with('-') {
            return (sock, None);
        }
        return (sock, Some(i));
    }
    (sock, None)
}

fn lookup_learned_typo(sock_override: Option<&str>, token: &str) -> Option<String> {
    let endpoint = sock_override
        .map(IpcEndpoint::from_raw)
        .unwrap_or_else(todo_ipc::default_endpoint);
    let mut client = Client::connect(&endpoint).ok()?;
    let resp = client.send(RequestEnvelope::query(0, Query::TypoList)).ok()?;
    let QueryResult::TypoList { entries } = unwrap_query(resp).ok()? else {
        return None;
    };
    entries
        .into_iter()
        .find(|e| e.from.eq_ignore_ascii_case(token))
        .map(|e| e.to)
}

fn run() -> Result<(), String> {
    let cli = parse_cli_with_fallbacks()?;
    let sock = cli
        .socket
        .map(IpcEndpoint::from_raw)
        .unwrap_or_else(todo_ipc::default_endpoint);

    let command = match cli.command {
        Some(c) => c,
        None => CliCommand::List {
            all: false,
            hidden: false,
            all_boards: false,
            board: None,
        },
    };

    match command {
        CliCommand::Completions { shell } => {
            let mut cmd = Cli::command();
            let target: Shell = shell.into();
            generate(target, &mut cmd, "todo", &mut std::io::stdout());
            Ok(())
        }

        CliCommand::Daemon { action } => match action.unwrap_or(DaemonCmd::Status) {
            DaemonCmd::Install {
                with_tray,
                http,
                static_dir,
                dry_run,
            } => service::install(
                with_tray,
                dry_run,
                &service::DaemonServiceOptions { http, static_dir },
            ),
            DaemonCmd::Uninstall { with_tray } => service::uninstall(with_tray),
            DaemonCmd::Start {
                with_tray,
                http,
                static_dir,
            } => service::start(
                &sock,
                with_tray,
                &service::DaemonServiceOptions { http, static_dir },
            ),
            DaemonCmd::Stop { with_tray } => service::stop(&sock, with_tray),
            DaemonCmd::Status => service::status(&sock),
        },

        CliCommand::Doctor => run_doctor(&sock),

        CliCommand::Status {
            json,
            stream,
            format,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            if stream {
                return c.subscribe_stream(|msg| {
                    if let Some(ref tpl) = format {
                        let summary_opt = match &msg {
                            ServerMessage::Response(r) => match &r.result {
                                Some(ResponsePayload::Subscribed { summary }) => Some(summary),
                                _ => None,
                            },
                            ServerMessage::Event {
                                payload: Event::StateChanged { summary, .. },
                            } => Some(summary),
                            _ => None,
                        };
                        if let Some(summary) = summary_opt {
                            println!("{}", render_status_template(tpl, summary, Utc::now()));
                        }
                    } else if let Ok(line) = serde_json::to_string(&msg) {
                        println!("{line}");
                    }
                });
            }
            let resp = c.send(RequestEnvelope::query(0, Query::StatusSummary))?;
            let QueryResult::StatusSummary(summary) = unwrap_query(resp)? else {
                return Err("unexpected response".into());
            };
            if let Some(tpl) = format {
                println!("{}", render_status_template(&tpl, &summary, Utc::now()));
            } else if json {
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
            repeat,
            priority,
            epic,
            under,
            later,
            board,
            off_board,
            no_split,
            sound,
            run,
            cwd,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let parent = under.as_deref().map(EntityRef::parse).transpose()?;
            let prio = Priority::parse(&priority)?;
            let hook = build_hook(run, cwd)?;
            let items = split_batch_items(&text.join(" "), no_split);
            if items.is_empty() {
                return Err("task text cannot be empty".into());
            }
            for item in items {
                let cmd = Command::TaskCreate {
                    text: item,
                    parent: parent.clone(),
                    is_epic: epic,
                    priority: prio,
                    due: due.clone(),
                    repeat: repeat.clone(),
                    board: board.clone(),
                    lane: if later { Lane::Later } else { Lane::Now },
                    off_board,
                    sound: sound.clone(),
                    on_fire: hook.clone(),
                };
                let resp = c.send(RequestEnvelope::command(0, cmd))?;
                let CommandResult::TaskCreated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                print!("added #{} {}", task.short_id, task.text);
                if let Some(d) = task.due_at {
                    print!(" (due {})", fmt_local_short(d));
                }
                if let Some(ref r) = task.recurrence {
                    print!(" [↻{r}]");
                }
                println!();
            }
            Ok(())
        }

        CliCommand::Sub {
            parent,
            text,
            due,
            repeat,
            priority,
            later,
            no_split,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let parent_ref = EntityRef::parse(&parent)?;
            let prio = Priority::parse(&priority)?;
            let items = split_batch_items(&text.join(" "), no_split);
            if items.is_empty() {
                return Err("subtask text cannot be empty".into());
            }
            for item in items {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskCreate {
                        text: item,
                        parent: Some(parent_ref.clone()),
                        is_epic: false,
                        priority: prio,
                        due: due.clone(),
                        repeat: repeat.clone(),
                        board: None,
                        lane: if later { Lane::Later } else { Lane::Now },
                        off_board: false,
                        sound: None,
                        on_fire: None,
                    },
                ))?;
                let CommandResult::TaskCreated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("added subtask #{} {}", task.short_id, task.text);
            }
            Ok(())
        }

        CliCommand::Epic {
            target,
            off,
            due,
            priority,
            board,
            later,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            if target.len() == 1
                && let Ok(entity) = EntityRef::parse(&target[0])
            {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskSetEpic {
                        id: entity,
                        is_epic: !off,
                    },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!(
                    "{} #{} {}",
                    if task.is_epic {
                        "marked epic"
                    } else {
                        "unmarked epic"
                    },
                    task.short_id,
                    task.text
                );
                return Ok(());
            }
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskCreate {
                    text: target.join(" "),
                    parent: None,
                    is_epic: true,
                    priority: Priority::parse(&priority)?,
                    due,
                    repeat: None,
                    board,
                    lane: if later { Lane::Later } else { Lane::Now },
                    off_board: false,
                    sound: None,
                    on_fire: None,
                },
            ))?;
            let CommandResult::TaskCreated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("added epic #{} {}", task.short_id, task.text);
            Ok(())
        }

        CliCommand::List {
            all,
            hidden,
            all_boards,
            board,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::TaskList {
                    include_completed: all,
                    include_hidden: hidden,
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
            print_flat_tasks(&tasks);
            Ok(())
        }

        CliCommand::Tree {
            all,
            hidden,
            all_boards,
            board,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::TaskList {
                    include_completed: all,
                    include_hidden: hidden,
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
            for line in format_tree_lines(&tasks, Utc::now()) {
                println!("{line}");
            }
            Ok(())
        }

        CliCommand::Panel {
            side,
            stack,
            boards,
            limit,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let sum_resp = c.send(RequestEnvelope::query(0, Query::StatusSummary))?;
            let QueryResult::StatusSummary(summary) = unwrap_query(sum_resp)? else {
                return Err("unexpected response".into());
            };
            let list_resp = c.send(RequestEnvelope::query(
                0,
                Query::TaskList {
                    include_completed: false,
                    include_hidden: false,
                    board: None,
                    all_boards: true,
                },
            ))?;
            let QueryResult::TaskList { tasks, .. } = unwrap_query(list_resp)? else {
                return Err("unexpected response".into());
            };

            let env_layout = std::env::var("TODO_PANEL_LAYOUT").ok();
            let layout = if side {
                PanelLayout::Side
            } else if stack {
                PanelLayout::Stack
            } else if env_layout
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("side"))
            {
                PanelLayout::Side
            } else {
                PanelLayout::Stack
            };

            let lim = limit
                .or_else(|| {
                    std::env::var("TODO_PANEL_LIMIT")
                        .ok()
                        .and_then(|v| v.parse::<usize>().ok())
                })
                .unwrap_or(6);

            let boards_raw = boards.or_else(|| std::env::var("TODO_PANEL_BOARDS").ok());
            let board_filter: Option<Vec<String>> = boards_raw.map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            });

            print_panel(
                &summary,
                &tasks,
                layout,
                board_filter.as_deref(),
                lim,
                Utc::now(),
            );
            Ok(())
        }

        CliCommand::Done { ids } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            for entity in expand_ids(&ids)? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskComplete { id: entity },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("completed #{} {}", task.short_id, task.text);
            }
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

        CliCommand::Rm { ids } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            for entity in expand_ids(&ids)? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskDelete { id: entity },
                ))?;
                let CommandResult::TaskDeleted { short_id, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("removed #{short_id}");
            }
            Ok(())
        }

        CliCommand::Restore { ids } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            for entity in expand_ids(&ids)? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskRestore { id: entity },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("restored #{} {}", task.short_id, task.text);
            }
            Ok(())
        }

        CliCommand::Hide { ids } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            for entity in expand_ids(&ids)? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskSetHidden {
                        id: entity,
                        hidden: true,
                    },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("hidden #{} {}", task.short_id, task.text);
            }
            Ok(())
        }

        CliCommand::Unhide { ids } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            for entity in expand_ids(&ids)? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskSetHidden {
                        id: entity,
                        hidden: false,
                    },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!("unhidden #{} {}", task.short_id, task.text);
            }
            Ok(())
        }

        CliCommand::Mv {
            id,
            under,
            root,
            board,
            add_board,
            rm_board,
            lane,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let parsed_lane = lane.as_deref().map(Lane::parse).transpose()?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskMove {
                    id: EntityRef::parse(&id)?,
                    parent: under.as_deref().map(EntityRef::parse).transpose()?,
                    clear_parent: root,
                    board,
                    add_board,
                    remove_board: rm_board,
                    lane: parsed_lane,
                },
            ))?;
            let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            let boards_str = if task.boards.is_empty() {
                "none".into()
            } else {
                task.boards.join(",")
            };
            println!(
                "moved #{} {} (boards: {boards_str}, lane: {})",
                task.short_id,
                task.text,
                task.lane.as_str()
            );
            Ok(())
        }

        CliCommand::Reorder {
            id,
            before,
            after,
            top,
            bottom,
        } => {
            let placement = if let Some(b) = before {
                ReorderPlacement::Before(EntityRef::parse(&b)?)
            } else if let Some(a) = after {
                ReorderPlacement::After(EntityRef::parse(&a)?)
            } else if top {
                ReorderPlacement::Top
            } else if bottom {
                ReorderPlacement::Bottom
            } else {
                return Err("specify one of --before, --after, --top, or --bottom".into());
            };
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::TaskReorder {
                    id: EntityRef::parse(&id)?,
                    placement,
                },
            ))?;
            let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            println!("reordered #{} {} (pos {})", task.short_id, task.text, task.position);
            Ok(())
        }

        CliCommand::Snooze { id, until } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let until_expr = until.join(" ");
            for entity in expand_ids(&[id])? {
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::TaskSnooze {
                        id: entity,
                        until: until_expr.clone(),
                    },
                ))?;
                let CommandResult::TaskUpdated { task, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                println!(
                    "snoozed #{} -> {}",
                    task.short_id,
                    task.due_at.map(fmt_local_short).unwrap_or_default()
                );
            }
            Ok(())
        }

        CliCommand::Search {
            query,
            archive,
            overdue,
            upcoming,
        } => {
            let q = query.join(" ");
            if q.trim().is_empty() && !overdue && !upcoming {
                return Err("provide a search query or --overdue / --upcoming".into());
            }
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::TaskSearch {
                    query: q,
                    include_archive: archive,
                    overdue,
                    upcoming,
                },
            ))?;
            let QueryResult::TaskList { tasks, .. } = unwrap_query(resp)? else {
                return Err("unexpected response".into());
            };
            if tasks.is_empty() {
                println!("No matching tasks.");
                return Ok(());
            }
            print_flat_tasks(&tasks);
            Ok(())
        }

        CliCommand::Archive {
            done,
            removed,
            since,
            until,
            limit,
            pick,
        } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::query(
                0,
                Query::ArchiveList {
                    done,
                    removed,
                    since,
                    until,
                    limit,
                },
            ))?;
            let QueryResult::TaskList { tasks, .. } = unwrap_query(resp)? else {
                return Err("unexpected response".into());
            };
            if pick {
                let chosen = pick_archive_restore(&tasks)?;
                for entity in chosen {
                    let r = c.send(RequestEnvelope::command(
                        0,
                        Command::TaskRestore { id: entity },
                    ))?;
                    if let CommandResult::TaskUpdated { task, .. } = unwrap_command(r)? {
                        println!("restored #{} {}", task.short_id, task.text);
                    }
                }
                return Ok(());
            }
            if tasks.is_empty() {
                println!("Archive is empty.");
                return Ok(());
            }
            print_flat_tasks(&tasks);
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

        CliCommand::Redo => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            let resp = c.send(RequestEnvelope::command(0, Command::Redo))?;
            let CommandResult::Redone { description, .. } = unwrap_command(resp)? else {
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

        CliCommand::Focus { action, args, epic } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            if action.eq_ignore_ascii_case("stop") {
                unwrap_command(c.send(RequestEnvelope::command(0, Command::FocusStop))?)?;
                println!("focus session stopped");
                return Ok(());
            }
            if action.eq_ignore_ascii_case("extend") {
                let dur = args.join(" ");
                if dur.trim().is_empty() {
                    return Err("specify duration to extend (e.g. `todo focus extend 15m`)".into());
                }
                let resp = c.send(RequestEnvelope::command(
                    0,
                    Command::FocusExtend { duration: dur },
                ))?;
                let CommandResult::FocusUpdated { focus, .. } = unwrap_command(resp)? else {
                    return Err("unexpected response".into());
                };
                if let Some(f) = focus {
                    println!("extended focus '{}' until {}", f.name, fmt_local_full(f.ends_at));
                }
                return Ok(());
            }
            let resp = c.send(RequestEnvelope::command(
                0,
                Command::FocusStart {
                    duration: action,
                    name: if args.is_empty() {
                        None
                    } else {
                        Some(args.join(" "))
                    },
                    group_epic: epic,
                },
            ))?;
            let CommandResult::FocusUpdated { focus, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            if let Some(f) = focus {
                println!(
                    "focus '{}' until {}{}",
                    f.name,
                    fmt_local_full(f.ends_at),
                    if epic { " (auto-epic enabled)" } else { "" }
                );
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
                alarm.fires_at.map(fmt_local_full).unwrap_or_default()
            );
            Ok(())
        }

        CliCommand::Alarm {
            at,
            label,
            repeat,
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
                    repeat,
                    sound,
                    on_fire: build_hook(run, cwd)?,
                },
            ))?;
            let CommandResult::AlarmUpdated { alarm, .. } = unwrap_command(resp)? else {
                return Err("unexpected response".into());
            };
            print!(
                "alarm #{} '{}' fires at {}",
                alarm.short_id,
                alarm.label,
                alarm.fires_at.map(fmt_local_full).unwrap_or_default()
            );
            if let Some(ref r) = alarm.recurrence {
                print!(" [↻{r}]");
            }
            println!();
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
                    (_, Some(dt), _) => fmt_local_full(dt),
                    _ => "-".into(),
                };
                let rec = a
                    .recurrence
                    .as_deref()
                    .map(|r| format!(" [↻{r}]"))
                    .unwrap_or_default();
                let hook = a
                    .on_fire
                    .as_ref()
                    .map(|h| format!(" [run: {}]", h.command))
                    .unwrap_or_default();
                println!(
                    "#{:<3} [{:<8}] {:<8} {} — {}{rec}{hook}",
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

        CliCommand::Config { action } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            match action.unwrap_or(ConfigCmd::List) {
                ConfigCmd::List => {
                    let resp = c.send(RequestEnvelope::query(0, Query::ConfigList))?;
                    let QueryResult::ConfigList { entries } = unwrap_query(resp)? else {
                        return Err("unexpected response".into());
                    };
                    if entries.is_empty() {
                        println!("No config entries set.");
                    } else {
                        for e in entries {
                            println!("{} = {}", e.key, e.value);
                        }
                    }
                }
                ConfigCmd::Get { key } => {
                    let resp = c.send(RequestEnvelope::query(0, Query::ConfigList))?;
                    let QueryResult::ConfigList { entries } = unwrap_query(resp)? else {
                        return Err("unexpected response".into());
                    };
                    match entries.into_iter().find(|e| e.key == key) {
                        Some(e) => println!("{}", e.value),
                        None => return Err(format!("config key '{key}' is not set")),
                    }
                }
                ConfigCmd::Set { key, value } => {
                    let resp = c.send(RequestEnvelope::command(
                        0,
                        Command::ConfigSet {
                            key,
                            value: Some(value),
                        },
                    ))?;
                    let CommandResult::ConfigUpdated { key, value, .. } = unwrap_command(resp)?
                    else {
                        return Err("unexpected response".into());
                    };
                    println!("{} = {}", key, value.unwrap_or_default());
                }
                ConfigCmd::Unset { key } => {
                    let resp = c.send(RequestEnvelope::command(
                        0,
                        Command::ConfigSet { key, value: None },
                    ))?;
                    let CommandResult::ConfigUpdated { key, .. } = unwrap_command(resp)? else {
                        return Err("unexpected response".into());
                    };
                    println!("unset {key}");
                }
            }
            Ok(())
        }

        CliCommand::Typos { action } => {
            let mut c = Client::connect_or_spawn(&sock, true)?;
            match action.unwrap_or(TyposCmd::List) {
                TyposCmd::List => {
                    let resp = c.send(RequestEnvelope::query(0, Query::TypoList))?;
                    let QueryResult::TypoList { entries } = unwrap_query(resp)? else {
                        return Err("unexpected response".into());
                    };
                    if entries.is_empty() {
                        println!("No learned typos.");
                    } else {
                        for e in entries {
                            println!("{} -> {}", e.from, e.to);
                        }
                    }
                }
                TyposCmd::Add { from, to } => {
                    unwrap_command(c.send(RequestEnvelope::command(
                        0,
                        Command::TypoSet {
                            from: from.clone(),
                            to: to.clone(),
                        },
                    ))?)?;
                    println!("typo added: {from} -> {to}");
                }
                TyposCmd::Rm { from } => {
                    unwrap_command(c.send(RequestEnvelope::command(
                        0,
                        Command::TypoRemove { from: from.clone() },
                    ))?)?;
                    println!("typo removed: {from}");
                }
            }
            Ok(())
        }
    }
}

fn run_doctor(sock: &IpcEndpoint) -> Result<(), String> {
    let caps = service::inspect_capabilities();
    let running = service::query_running_daemon(sock);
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
                    .map(fmt_local_full)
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

fn print_flat_tasks(tasks: &[TaskView]) {
    let now = Utc::now();
    for t in tasks {
        let mark = match t.status {
            TaskStatus::Completed => "[x]",
            TaskStatus::Pending => "[ ]",
            TaskStatus::Removed => "[-]",
        };
        let epic_tag = if t.is_epic { "EPIC " } else { "" };
        let prog_tag = if t.is_epic || t.children_total > 0 {
            format!(" [{}/{}]", t.children_done, t.children_total)
        } else {
            String::new()
        };
        let lane_tag = if t.lane == Lane::Later { " (later)" } else { "" };
        let hidden_tag = if t.hidden { " (hidden)" } else { "" };
        let prio_tag = match t.priority {
            Priority::High => " !high",
            Priority::Medium => " !med",
            Priority::Low => " !low",
            Priority::None => "",
        };
        let rec_tag = t
            .recurrence
            .as_deref()
            .map(|r| format!(" [↻{r}]"))
            .unwrap_or_default();
        let due_tag = t
            .due_at
            .map(|d| {
                if t.status == TaskStatus::Pending && d < now {
                    format!(" [OVERDUE {}]", fmt_local_short(d))
                } else {
                    format!(" [due {}]", fmt_local_short(d))
                }
            })
            .unwrap_or_default();
        let boards_tag = if t.boards.len() > 1 {
            format!(" [@{}]", t.boards.join(","))
        } else {
            String::new()
        };
        println!(
            "{mark} #{:<3} {epic_tag}{}{prog_tag}{prio_tag}{lane_tag}{hidden_tag}{rec_tag}{due_tag}{boards_tag}",
            t.short_id, t.text
        );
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
        println!("focus: '{}' until {}", f.name, fmt_local_full(f.ends_at));
    }
    for a in &s.ringing_alarms {
        println!("RINGING: #{} {}", a.short_id, a.label);
    }
    if let Some(ref a) = s.next_alarm {
        println!(
            "next: #{} {} ({})",
            a.short_id,
            a.label,
            a.fires_at.map(fmt_local_full).unwrap_or_default()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_completions_for_all_supported_shells() {
        for sh in [
            CompletionShell::Bash,
            CompletionShell::Zsh,
            CompletionShell::Fish,
            CompletionShell::Powershell,
            CompletionShell::Elvish,
        ] {
            let mut cmd = Cli::command();
            let mut buf = Vec::new();
            generate(Shell::from(sh), &mut cmd, "todo", &mut buf);
            let script = String::from_utf8(buf).unwrap();
            assert!(!script.is_empty());
            assert!(script.contains("todo"));
        }
    }
}
