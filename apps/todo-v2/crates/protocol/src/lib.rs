use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROTOCOL_VERSION: u32 = 1;

// ---------------------------------------------------------------------------
// Wire envelopes (NDJSON over Unix socket / Named pipe, JSON frames over WS)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RequestEnvelope {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: u64,
    pub v: u32,
    #[serde(flatten)]
    pub kind: RequestKind,
}

impl RequestEnvelope {
    pub fn command(id: u64, command: Command) -> Self {
        Self {
            id,
            v: PROTOCOL_VERSION,
            kind: RequestKind::Command { payload: command },
        }
    }

    pub fn query(id: u64, query: Query) -> Self {
        Self {
            id,
            v: PROTOCOL_VERSION,
            kind: RequestKind::Query { payload: query },
        }
    }

    pub fn subscribe(id: u64) -> Self {
        Self {
            id,
            v: PROTOCOL_VERSION,
            kind: RequestKind::Subscribe,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestKind {
    Command { payload: Command },
    Query { payload: Query },
    Subscribe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServerMessage {
    Response(ResponseEnvelope),
    Event { payload: Event },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ResponseEnvelope {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub id: u64,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub result: Option<ResponsePayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<ProtocolError>,
}

impl ResponseEnvelope {
    pub fn ok(id: u64, result: ResponsePayload) -> Self {
        Self {
            id,
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: u64, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            result: None,
            error: Some(ProtocolError {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ResponsePayload {
    Command(CommandResult),
    Query(QueryResult),
    Subscribed { summary: StatusSummary },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ProtocolError {
    pub code: String,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Domain references & enums
// ---------------------------------------------------------------------------

/// Human-friendly CLI ref (#4 / 4) or stable machine UUIDv7.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(untagged)]
pub enum EntityRef {
    ShortId(#[cfg_attr(feature = "ts", ts(type = "number"))] i64),
    Uuid(Uuid),
}

impl EntityRef {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim().trim_start_matches('#');
        if let Ok(short) = trimmed.parse::<i64>() {
            return Ok(Self::ShortId(short));
        }
        if let Ok(uuid) = Uuid::parse_str(trimmed) {
            return Ok(Self::Uuid(uuid));
        }
        Err(format!("invalid reference '{raw}': expected numeric ID or UUID"))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    None,
    Low,
    Medium,
    High,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "" => Ok(Self::None),
            "low" | "l" => Ok(Self::Low),
            "medium" | "med" | "m" => Ok(Self::Medium),
            "high" | "h" => Ok(Self::High),
            other => Err(format!("unknown priority '{other}' (expected none|low|medium|high)")),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Lane {
    #[default]
    Now,
    Later,
}

impl Lane {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Later => "later",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "now" => Ok(Self::Now),
            "later" => Ok(Self::Later),
            other => Err(format!("unknown lane '{other}' (expected now|later)")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Completed,
    Removed,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Removed => "removed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AlarmKind {
    Timer,
    Alarm,
    Reminder,
}

impl AlarmKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timer => "timer",
            Self::Alarm => "alarm",
            Self::Reminder => "reminder",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum AlarmStatus {
    Armed,
    Paused,
    Ringing,
    Dismissed,
}

impl AlarmStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Armed => "armed",
            Self::Paused => "paused",
            Self::Ringing => "ringing",
            Self::Dismissed => "dismissed",
        }
    }
}

/// Cross-platform shell hook executed by `todod` when an alarm or reminder fires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HookSpec {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cwd: Option<String>,
}

/// Placement instruction for sibling task reordering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum ReorderPlacement {
    Before(EntityRef),
    After(EntityRef),
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ConfigEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TypoEntry {
    pub from: String,
    pub to: String,
}

// ---------------------------------------------------------------------------
// Commands (Mutations)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum Command {
    TaskCreate {
        text: String,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        parent: Option<EntityRef>,
        #[serde(default)]
        is_epic: bool,
        #[serde(default)]
        priority: Priority,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        due: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        repeat: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        board: Option<String>,
        #[serde(default)]
        lane: Lane,
        #[serde(default)]
        off_board: bool,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        sound: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        on_fire: Option<HookSpec>,
    },
    TaskComplete {
        id: EntityRef,
    },
    TaskDelete {
        id: EntityRef,
    },
    TaskRestore {
        id: EntityRef,
    },
    TaskEdit {
        id: EntityRef,
        text: String,
    },
    TaskSnooze {
        id: EntityRef,
        until: String,
    },
    TaskMove {
        id: EntityRef,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        parent: Option<EntityRef>,
        #[serde(default)]
        clear_parent: bool,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        board: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        add_board: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        remove_board: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        lane: Option<Lane>,
    },
    TaskReorder {
        id: EntityRef,
        placement: ReorderPlacement,
    },
    TaskSetHidden {
        id: EntityRef,
        hidden: bool,
    },
    TaskSetEpic {
        id: EntityRef,
        is_epic: bool,
    },
    BoardCreate {
        name: String,
        #[serde(default)]
        activate: bool,
    },
    BoardUse {
        name: Option<String>,
    },
    FocusStart {
        duration: String,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        name: Option<String>,
        #[serde(default)]
        group_epic: bool,
    },
    FocusExtend {
        duration: String,
    },
    FocusStop,
    TimerStart {
        duration: String,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        label: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        sound: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        on_fire: Option<HookSpec>,
    },
    AlarmCreate {
        at: String,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        label: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        repeat: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        sound: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        on_fire: Option<HookSpec>,
    },
    AlarmAction {
        id: EntityRef,
        action: AlarmActionKind,
    },
    Undo,
    Redo,
    ConfigSet {
        key: String,
        value: Option<String>,
    },
    TypoSet {
        from: String,
        to: String,
    },
    TypoRemove {
        from: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AlarmActionKind {
    Dismiss,
    Snooze { duration: String },
    Pause,
    Resume,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", content = "data", rename_all = "snake_case")]
pub enum CommandResult {
    TaskCreated {
        task: TaskView,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    TaskUpdated {
        task: TaskView,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    TaskDeleted {
        id: Uuid,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        short_id: i64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    BoardUpdated {
        board: Option<BoardView>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    FocusUpdated {
        focus: Option<FocusView>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    AlarmUpdated {
        alarm: AlarmView,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    Undone {
        description: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    Redone {
        description: String,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    ConfigUpdated {
        key: String,
        value: Option<String>,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
    TypoUpdated {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
    },
}

// ---------------------------------------------------------------------------
// Queries (Read-only projections)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum Query {
    Ping,
    StatusSummary,
    TaskList {
        #[serde(default)]
        include_completed: bool,
        #[serde(default)]
        include_hidden: bool,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        board: Option<String>,
        #[serde(default)]
        all_boards: bool,
    },
    TaskSearch {
        query: String,
        #[serde(default)]
        include_archive: bool,
        #[serde(default)]
        overdue: bool,
        #[serde(default)]
        upcoming: bool,
    },
    ArchiveList {
        #[serde(default)]
        done: bool,
        #[serde(default)]
        removed: bool,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        since: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        until: Option<String>,
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional))]
        limit: Option<u32>,
    },
    BoardList,
    AlarmsList {
        #[serde(default)]
        include_dismissed: bool,
    },
    ConfigList,
    TypoList,
    DaemonInfo,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "op", content = "data", rename_all = "snake_case")]
pub enum QueryResult {
    Pong {
        protocol_version: u32,
    },
    StatusSummary(StatusSummary),
    TaskList {
        tasks: Vec<TaskView>,
        active_board: Option<String>,
    },
    BoardList {
        boards: Vec<BoardView>,
    },
    AlarmsList {
        alarms: Vec<AlarmView>,
    },
    ConfigList {
        entries: Vec<ConfigEntry>,
    },
    TypoList {
        entries: Vec<TypoEntry>,
    },
    DaemonInfo(DaemonInfo),
}

// ---------------------------------------------------------------------------
// Events (Live Pub/Sub stream from todod)
// ---------------------------------------------------------------------------

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum Event {
    StateChanged {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        seq: u64,
        summary: StatusSummary,
    },
    AlarmRinging {
        alarm: AlarmView,
    },
    FocusEnded {
        focus: FocusView,
    },
}

// ---------------------------------------------------------------------------
// Shared Views / Projections
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TaskView {
    pub id: Uuid,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub short_id: i64,
    pub parent_id: Option<Uuid>,
    pub text: String,
    pub is_epic: bool,
    pub priority: Priority,
    pub status: TaskStatus,
    pub due_at: Option<DateTime<Utc>>,
    pub board: Option<String>,
    #[serde(default)]
    pub boards: Vec<String>,
    pub lane: Lane,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub position: i64,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub children_done: u32,
    #[serde(default)]
    pub children_total: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recurrence: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TaskCompact {
    pub id: Uuid,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub short_id: i64,
    pub text: String,
    pub priority: Priority,
    pub due_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BoardView {
    pub id: Uuid,
    pub name: String,
    pub is_active: bool,
    pub pending_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FocusView {
    pub id: Uuid,
    pub name: String,
    pub started_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AlarmView {
    pub id: Uuid,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub short_id: i64,
    pub kind: AlarmKind,
    pub task_id: Option<Uuid>,
    pub label: String,
    pub fires_at: Option<DateTime<Utc>>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub remaining_ms: Option<i64>,
    pub status: AlarmStatus,
    pub sound: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recurrence: Option<String>,
    pub on_fire: Option<HookSpec>,
}

/// Shared projection consumed identically by CLI, Tray, Waybar, Web, and Tauri GUI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatusSummary {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    pub active_board: Option<String>,
    #[serde(default)]
    pub boards: Vec<String>,
    pub active_focus: Option<FocusView>,
    pub next_alarm: Option<AlarmView>,
    pub ringing_alarms: Vec<AlarmView>,
    #[serde(default)]
    pub paused_alarms: Vec<AlarmView>,
    pub overdue_count: u32,
    pub pending_count: u32,
    pub now_tasks: Vec<TaskCompact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DaemonInfo {
    pub protocol_version: u32,
    pub pid: u32,
    pub db_path: String,
    pub socket_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub http_url: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub uptime_secs: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub seq: u64,
    pub next_wakeup_at: Option<DateTime<Utc>>,
}

#[cfg(all(test, feature = "ts"))]
mod ts_export {
    use super::*;
    use std::path::PathBuf;
    use ts_rs::{Config, TS};

    #[test]
    fn export_typescript_bindings() {
        let out_dir = std::env::var("TS_RS_EXPORT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/generated")
            });
        std::fs::create_dir_all(&out_dir).expect("create generated ts dir");

        let cfg = Config::from_env().with_out_dir(&out_dir);

        // Export every public protocol type deterministically.
        RequestEnvelope::export_all(&cfg).expect("export RequestEnvelope");
        RequestKind::export_all(&cfg).expect("export RequestKind");
        ServerMessage::export_all(&cfg).expect("export ServerMessage");
        DaemonInfo::export_all(&cfg).expect("export DaemonInfo");
        ConfigEntry::export_all(&cfg).expect("export ConfigEntry");
        TypoEntry::export_all(&cfg).expect("export TypoEntry");

        let exports = [
            "AlarmActionKind",
            "AlarmKind",
            "AlarmStatus",
            "AlarmView",
            "BoardView",
            "Command",
            "CommandResult",
            "ConfigEntry",
            "DaemonInfo",
            "EntityRef",
            "Event",
            "FocusView",
            "HookSpec",
            "Lane",
            "Priority",
            "ProtocolError",
            "Query",
            "QueryResult",
            "ReorderPlacement",
            "RequestEnvelope",
            "RequestKind",
            "ResponseEnvelope",
            "ResponsePayload",
            "ServerMessage",
            "StatusSummary",
            "TaskCompact",
            "TaskStatus",
            "TaskView",
            "TypoEntry",
        ];

        let mut barrel = String::from(
            "// Auto-generated from `crates/protocol` via `ts-rs`. Do not edit by hand.\n",
        );
        barrel.push_str(&format!(
            "export const PROTOCOL_VERSION = {PROTOCOL_VERSION} as const;\n\n"
        ));
        for name in exports {
            barrel.push_str(&format!("export type {{ {name} }} from \"./{name}\";\n"));
        }
        std::fs::write(out_dir.join("index.ts"), barrel).expect("write generated index.ts");
    }
}
