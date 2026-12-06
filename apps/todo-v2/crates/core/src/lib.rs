pub mod clock;
pub mod error;
pub mod schema;
pub mod time_parse;

use crate::clock::{Clock, SystemClock};
use crate::error::{CoreError, CoreResult};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use todo_protocol::*;
use uuid::Uuid;

pub struct ExecutionOutcome {
    pub result: CommandResult,
    pub summary: StatusSummary,
    pub events: Vec<Event>,
}

pub struct DueOutcome {
    pub triggered_alarms: Vec<AlarmView>,
    pub ended_focus: Vec<FocusView>,
    pub events: Vec<Event>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum UndoAction {
    DeleteTask { id: Uuid },
    RestoreTaskStatus { id: Uuid, prev_status: TaskStatus, prev_completed_at: Option<DateTime<Utc>> },
    RestoreTaskText { id: Uuid, prev_text: String },
}

pub struct Core {
    conn: Connection,
    clock: Arc<dyn Clock>,
}

impl Core {
    pub fn open(path: impl AsRef<Path>) -> CoreResult<Self> {
        let conn = Connection::open(path)?;
        schema::configure_and_migrate(&conn)?;
        Ok(Self {
            conn,
            clock: Arc::new(SystemClock),
        })
    }

    pub fn open_in_memory(clock: Arc<dyn Clock>) -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        schema::configure_and_migrate(&conn)?;
        Ok(Self { conn, clock })
    }

    pub fn current_seq(&self) -> CoreResult<u64> {
        let seq: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(seq), 0) FROM events",
            [],
            |row| row.get(0),
        )?;
        Ok(seq as u64)
    }

    pub fn execute(&mut self, cmd: Command) -> CoreResult<ExecutionOutcome> {
        let now = self.clock.now_utc();
        let result = match cmd {
            Command::TaskCreate {
                text,
                parent,
                is_epic,
                priority,
                due,
                board,
                lane,
                off_board,
                sound,
                on_fire,
            } => self.cmd_task_create(
                now, text, parent, is_epic, priority, due, board, lane, off_board, sound, on_fire,
            )?,
            Command::TaskComplete { id } => self.cmd_task_set_status(now, id, TaskStatus::Completed)?,
            Command::TaskDelete { id } => self.cmd_task_delete(now, id)?,
            Command::TaskEdit { id, text } => self.cmd_task_edit(now, id, text)?,
            Command::TaskSnooze { id, until } => self.cmd_task_snooze(now, id, &until)?,
            Command::BoardCreate { name, activate } => self.cmd_board_create(now, &name, activate)?,
            Command::BoardUse { name } => self.cmd_board_use(now, name.as_deref())?,
            Command::FocusStart { duration, name } => {
                self.cmd_focus_start(now, &duration, name.as_deref())?
            }
            Command::FocusExtend { duration } => self.cmd_focus_extend(now, &duration)?,
            Command::FocusStop => self.cmd_focus_stop(now)?,
            Command::TimerStart {
                duration,
                label,
                sound,
                on_fire,
            } => self.cmd_timer_start(now, &duration, label, sound, on_fire)?,
            Command::AlarmCreate {
                at,
                label,
                sound,
                on_fire,
            } => self.cmd_alarm_create(now, &at, label, sound, on_fire)?,
            Command::AlarmAction { id, action } => self.cmd_alarm_action(now, id, action)?,
            Command::Undo => self.cmd_undo(now)?,
        };

        let summary = self.status_summary()?;
        let events = vec![Event::StateChanged {
            seq: summary.seq,
            summary: summary.clone(),
        }];

        Ok(ExecutionOutcome {
            result,
            summary,
            events,
        })
    }

    pub fn query(&self, query: Query) -> CoreResult<QueryResult> {
        match query {
            Query::Ping => Ok(QueryResult::Pong {
                protocol_version: PROTOCOL_VERSION,
            }),
            Query::StatusSummary => Ok(QueryResult::StatusSummary(self.status_summary()?)),
            Query::TaskList {
                include_completed,
                board,
                all_boards,
            } => {
                let active_board = self.active_board_name()?;
                let board_filter = if all_boards {
                    None
                } else {
                    board.or_else(|| active_board.clone())
                };
                let tasks = self.list_tasks(include_completed, board_filter.as_deref())?;
                Ok(QueryResult::TaskList {
                    tasks,
                    active_board,
                })
            }
            Query::BoardList => Ok(QueryResult::BoardList {
                boards: self.list_boards()?,
            }),
            Query::AlarmsList { include_dismissed } => Ok(QueryResult::AlarmsList {
                alarms: self.list_alarms(include_dismissed)?,
            }),
            Query::DaemonInfo => Err(CoreError::InvalidInput(
                "DaemonInfo must be answered by todod".into(),
            )),
        }
    }

    /// Computes the earliest upcoming instant `todod` needs to wake up for.
    pub fn next_wakeup_at(&self) -> CoreResult<Option<DateTime<Utc>>> {
        let next_alarm: Option<String> = self
            .conn
            .query_row(
                "SELECT MIN(fires_at) FROM alarms WHERE status = 'armed' AND fires_at IS NOT NULL",
                [],
                |row| row.get(0),
            )?;
        let next_focus: Option<String> = self.conn.query_row(
            "SELECT MIN(ends_at) FROM focus_sessions WHERE status = 'active'",
            [],
            |row| row.get(0),
        )?;

        let a = next_alarm.and_then(|s| parse_dt(&s).ok());
        let f = next_focus.and_then(|s| parse_dt(&s).ok());
        Ok(match (a, f) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (Some(x), None) | (None, Some(x)) => Some(x),
            (None, None) => None,
        })
    }

    /// Recomputes `fires_at` (and linked task `due_at`) for armed alarms that were
    /// scheduled using a floating wall-clock local time (e.g. `08:00`, `tomorrow 9:00`).
    /// Returns the number of alarms whose UTC trigger instant changed due to a DST or
    /// timezone offset shift.
    pub fn reconcile_floating_times(&mut self) -> CoreResult<usize> {
        let now = self.clock.now_utc();
        let now_str = now.to_rfc3339();
        let offset_secs = self.clock.local_offset_secs();

        let mut stmt = self.conn.prepare(
            "SELECT id, task_id, fires_at, floating_local FROM alarms
             WHERE status = 'armed' AND floating_local IS NOT NULL",
        )?;
        let rows: Vec<(String, Option<String>, Option<String>, String)> = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let mut shifted = 0usize;
        for (alarm_id, task_id, current_fires, floating_str) in rows {
            let Some(naive) = parse_floating_local(&floating_str) else {
                continue;
            };
            let resolved_utc = time_parse::resolve_floating_local(naive, offset_secs);
            let new_fires_str = resolved_utc.to_rfc3339();
            if current_fires.as_deref() != Some(new_fires_str.as_str()) {
                self.conn.execute(
                    "UPDATE alarms SET fires_at = ?1, updated_at = ?2 WHERE id = ?3",
                    params![&new_fires_str, &now_str, &alarm_id],
                )?;
                if let Some(tid) = task_id {
                    self.conn.execute(
                        "UPDATE tasks SET due_at = ?1, updated_at = ?2 WHERE id = ?3",
                        params![&new_fires_str, &now_str, &tid],
                    )?;
                }
                shifted += 1;
            }
        }

        Ok(shifted)
    }

    /// Reconciles floating local alarms, marks any due armed alarms as `ringing`,
    /// and ends expired focus sessions.
    pub fn process_due(&mut self) -> CoreResult<DueOutcome> {
        let shifted = self.reconcile_floating_times()?;
        let now = self.clock.now_utc();
        let now_str = now.to_rfc3339();

        let mut stmt = self.conn.prepare(
            "SELECT id FROM alarms
             WHERE status = 'armed' AND fires_at IS NOT NULL AND fires_at <= ?1
             ORDER BY fires_at ASC",
        )?;
        let due_alarm_ids: Vec<String> = stmt
            .query_map(params![&now_str], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        let mut triggered_alarms = Vec::new();
        let mut events = Vec::new();

        for id_str in due_alarm_ids {
            self.conn.execute(
                "UPDATE alarms SET status = 'ringing', updated_at = ?1 WHERE id = ?2",
                params![&now_str, &id_str],
            )?;
            let uuid = parse_uuid(&id_str)?;
            let alarm = self.get_alarm_by_uuid(uuid)?;
            self.record_event(now, "alarm.ringing", &alarm, None)?;
            events.push(Event::AlarmRinging {
                alarm: alarm.clone(),
            });
            triggered_alarms.push(alarm);
        }

        let mut fstmt = self.conn.prepare(
            "SELECT id, name, started_at, ends_at FROM focus_sessions
             WHERE status = 'active' AND ends_at <= ?1",
        )?;
        let due_focus: Vec<FocusView> = fstmt
            .query_map(params![&now_str], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|(id, name, started, ends)| {
                Some(FocusView {
                    id: parse_uuid(&id).ok()?,
                    name,
                    started_at: parse_dt(&started).ok()?,
                    ends_at: parse_dt(&ends).ok()?,
                })
            })
            .collect();
        drop(fstmt);

        for focus in &due_focus {
            self.conn.execute(
                "UPDATE focus_sessions SET status = 'ended' WHERE id = ?1",
                params![focus.id.to_string()],
            )?;
            self.record_event(now, "focus.ended", focus, None)?;
            events.push(Event::FocusEnded {
                focus: focus.clone(),
            });
        }

        if shifted > 0 || !triggered_alarms.is_empty() || !due_focus.is_empty() {
            let summary = self.status_summary()?;
            events.push(Event::StateChanged {
                seq: summary.seq,
                summary,
            });
        }

        Ok(DueOutcome {
            triggered_alarms,
            ended_focus: due_focus,
            events,
        })
    }

    pub fn status_summary(&self) -> CoreResult<StatusSummary> {
        let now = self.clock.now_utc();
        let now_str = now.to_rfc3339();
        let seq = self.current_seq()?;
        let active_board = self.active_board_name()?;
        let boards: Vec<String> = self.list_boards()?.into_iter().map(|b| b.name).collect();
        let active_focus = self.active_focus()?;

        let ringing_alarms = self.list_alarms_by_status(AlarmStatus::Ringing)?;
        let paused_alarms = self.list_alarms_by_status(AlarmStatus::Paused)?;
        let next_alarm = self
            .conn
            .query_row(
                "SELECT id FROM alarms
                 WHERE status = 'armed' AND fires_at IS NOT NULL
                 ORDER BY fires_at ASC LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .map(|id| parse_uuid(&id).and_then(|u| self.get_alarm_by_uuid(u)))
            .transpose()?;

        let overdue_count: u32 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks
             WHERE status = 'pending' AND due_at IS NOT NULL AND due_at < ?1",
            params![&now_str],
            |row| row.get(0),
        )?;

        let pending_count: u32 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE status = 'pending'",
            [],
            |row| row.get(0),
        )?;

        let now_tasks = self.list_now_compact(active_board.as_deref(), 5)?;

        Ok(StatusSummary {
            seq,
            active_board,
            boards,
            active_focus,
            next_alarm,
            ringing_alarms,
            paused_alarms,
            overdue_count,
            pending_count,
            now_tasks,
        })
    }

    // -----------------------------------------------------------------------
    // Command handlers
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn cmd_task_create(
        &mut self,
        now: DateTime<Utc>,
        text: String,
        parent: Option<EntityRef>,
        is_epic: bool,
        priority: Priority,
        due: Option<String>,
        board: Option<String>,
        lane: Lane,
        off_board: bool,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(CoreError::InvalidInput("task text cannot be empty".into()));
        }

        let parent_id = match parent {
            Some(r) => Some(self.resolve_task_uuid(&r)?),
            None => None,
        };

        let parsed_due = match due.as_deref() {
            Some(expr) => Some(time_parse::parse_when_with_offset(
                expr,
                now,
                self.clock.local_offset_secs(),
            )?),
            None => None,
        };
        let due_at = parsed_due.map(|p| p.utc);
        let floating_str = parsed_due
            .and_then(|p| p.floating_local)
            .map(format_floating_local);

        let board_id = if off_board {
            None
        } else if let Some(ref bname) = board {
            Some(self.find_board_id_by_name(bname)?)
        } else {
            self.active_board_id()?
        };

        let id = Uuid::now_v7();
        let short_id = self.next_short_id("tasks")?;
        let now_str = now.to_rfc3339();
        let due_str = due_at.map(|d| d.to_rfc3339());

        self.conn.execute(
            "INSERT INTO tasks
             (id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id, lane, position, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                id.to_string(),
                short_id,
                parent_id.map(|u| u.to_string()),
                &text,
                is_epic as i32,
                priority.as_str(),
                due_str,
                board_id.map(|u| u.to_string()),
                lane.as_str(),
                short_id,
                &now_str,
            ],
        )?;

        // Automatically arm a reminder alarm when a due date is supplied.
        if let Some(fires_at) = due_at {
            let alarm_id = Uuid::now_v7();
            let alarm_short = self.next_short_id("alarms")?;
            self.conn.execute(
                "INSERT INTO alarms
                 (id, short_id, kind, task_id, label, fires_at, floating_local, status, sound, hook_cmd, hook_cwd, created_at, updated_at)
                 VALUES (?1, ?2, 'reminder', ?3, ?4, ?5, ?6, 'armed', ?7, ?8, ?9, ?10, ?10)",
                params![
                    alarm_id.to_string(),
                    alarm_short,
                    id.to_string(),
                    &text,
                    fires_at.to_rfc3339(),
                    floating_str,
                    sound,
                    on_fire.as_ref().map(|h| h.command.as_str()),
                    on_fire.as_ref().and_then(|h| h.cwd.as_deref()),
                    &now_str,
                ],
            )?;
        }

        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.created",
            &task,
            Some(&UndoAction::DeleteTask { id }),
        )?;

        Ok(CommandResult::TaskCreated { task, seq })
    }

    fn cmd_task_set_status(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        new_status: TaskStatus,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let prev = self.get_task_by_uuid(id)?;
        let now_str = now.to_rfc3339();
        let completed_at = if new_status == TaskStatus::Completed {
            Some(now_str.clone())
        } else {
            None
        };

        self.conn.execute(
            "UPDATE tasks SET status = ?1, updated_at = ?2, completed_at = ?3 WHERE id = ?4",
            params![new_status.as_str(), &now_str, completed_at, id.to_string()],
        )?;

        if new_status != TaskStatus::Pending {
            self.conn.execute(
                "UPDATE alarms SET status = 'dismissed', updated_at = ?1
                 WHERE task_id = ?2 AND status IN ('armed', 'ringing', 'paused')",
                params![&now_str, id.to_string()],
            )?;
        }

        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.updated",
            &task,
            Some(&UndoAction::RestoreTaskStatus {
                id,
                prev_status: prev.status,
                prev_completed_at: prev.completed_at,
            }),
        )?;

        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_task_delete(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let prev = self.get_task_by_uuid(id)?;
        let now_str = now.to_rfc3339();

        self.conn.execute(
            "UPDATE tasks SET status = 'removed', updated_at = ?1 WHERE id = ?2",
            params![&now_str, id.to_string()],
        )?;
        self.conn.execute(
            "UPDATE alarms SET status = 'dismissed', updated_at = ?1
             WHERE task_id = ?2 AND status IN ('armed', 'ringing', 'paused')",
            params![&now_str, id.to_string()],
        )?;

        let seq = self.record_event(
            now,
            "task.deleted",
            &prev,
            Some(&UndoAction::RestoreTaskStatus {
                id,
                prev_status: prev.status,
                prev_completed_at: prev.completed_at,
            }),
        )?;

        Ok(CommandResult::TaskDeleted {
            id,
            short_id: prev.short_id,
            seq,
        })
    }

    fn cmd_task_edit(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        text: String,
    ) -> CoreResult<CommandResult> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(CoreError::InvalidInput("task text cannot be empty".into()));
        }
        let id = self.resolve_task_uuid(&entity)?;
        let prev = self.get_task_by_uuid(id)?;
        let now_str = now.to_rfc3339();

        self.conn.execute(
            "UPDATE tasks SET text = ?1, updated_at = ?2 WHERE id = ?3",
            params![&text, &now_str, id.to_string()],
        )?;

        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.edited",
            &task,
            Some(&UndoAction::RestoreTaskText {
                id,
                prev_text: prev.text,
            }),
        )?;

        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_task_snooze(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        until: &str,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let parsed = time_parse::parse_when_with_offset(until, now, self.clock.local_offset_secs())?;
        let now_str = now.to_rfc3339();
        let due_str = parsed.utc.to_rfc3339();
        let floating_str = parsed.floating_local.map(format_floating_local);

        self.conn.execute(
            "UPDATE tasks SET due_at = ?1, updated_at = ?2 WHERE id = ?3",
            params![&due_str, &now_str, id.to_string()],
        )?;

        // Rearm existing reminder or create a new one.
        let updated = self.conn.execute(
            "UPDATE alarms SET fires_at = ?1, floating_local = ?2, status = 'armed', updated_at = ?3
             WHERE task_id = ?4",
            params![&due_str, &floating_str, &now_str, id.to_string()],
        )?;

        let task = self.get_task_by_uuid(id)?;
        if updated == 0 {
            let alarm_id = Uuid::now_v7();
            let alarm_short = self.next_short_id("alarms")?;
            self.conn.execute(
                "INSERT INTO alarms
                 (id, short_id, kind, task_id, label, fires_at, floating_local, status, created_at, updated_at)
                 VALUES (?1, ?2, 'reminder', ?3, ?4, ?5, ?6, 'armed', ?7, ?7)",
                params![
                    alarm_id.to_string(),
                    alarm_short,
                    id.to_string(),
                    &task.text,
                    &due_str,
                    &floating_str,
                    &now_str,
                ],
            )?;
        }

        let seq = self.record_event(now, "task.snoozed", &task, None)?;
        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_board_create(
        &mut self,
        now: DateTime<Utc>,
        name: &str,
        activate: bool,
    ) -> CoreResult<CommandResult> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::InvalidInput("board name cannot be empty".into()));
        }
        let id = Uuid::now_v7();
        if activate {
            self.conn.execute("UPDATE boards SET is_active = 0", [])?;
        }
        self.conn
            .execute(
                "INSERT INTO boards (id, name, is_active, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id.to_string(), name, activate as i32, now.to_rfc3339()],
            )
            .map_err(|e| match e {
                rusqlite::Error::SqliteFailure(err, _)
                    if err.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    CoreError::Conflict(format!("board '{name}' already exists"))
                }
                other => CoreError::Db(other),
            })?;

        let board = self.get_board_by_uuid(id)?;
        let seq = self.record_event(now, "board.created", &board, None)?;
        Ok(CommandResult::BoardUpdated {
            board: Some(board),
            seq,
        })
    }

    fn cmd_board_use(
        &mut self,
        now: DateTime<Utc>,
        name: Option<&str>,
    ) -> CoreResult<CommandResult> {
        self.conn.execute("UPDATE boards SET is_active = 0", [])?;
        let board = match name {
            Some(n) => {
                let id = self.find_board_id_by_name(n)?;
                self.conn.execute(
                    "UPDATE boards SET is_active = 1 WHERE id = ?1",
                    params![id.to_string()],
                )?;
                Some(self.get_board_by_uuid(id)?)
            }
            None => None,
        };
        let seq = self.record_event(now, "board.active_changed", &board, None)?;
        Ok(CommandResult::BoardUpdated { board, seq })
    }

    fn cmd_focus_start(
        &mut self,
        now: DateTime<Utc>,
        duration_expr: &str,
        name: Option<&str>,
    ) -> CoreResult<CommandResult> {
        let dur = time_parse::parse_duration(duration_expr)?;
        if dur > Duration::hours(24) {
            return Err(CoreError::InvalidInput(
                "focus sessions cannot exceed 24h".into(),
            ));
        }

        // End any previously active focus session cleanly.
        self.conn.execute(
            "UPDATE focus_sessions SET status = 'ended' WHERE status = 'active'",
            [],
        )?;

        let id = Uuid::now_v7();
        let ends_at = now + dur;
        let label = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("Focus {}", now.format("%H:%M")));
        let board_id = self.active_board_id()?;

        self.conn.execute(
            "INSERT INTO focus_sessions (id, name, board_id, started_at, ends_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, 'active')",
            params![
                id.to_string(),
                &label,
                board_id.map(|u| u.to_string()),
                now.to_rfc3339(),
                ends_at.to_rfc3339(),
            ],
        )?;

        let focus = FocusView {
            id,
            name: label,
            started_at: now,
            ends_at,
        };
        let seq = self.record_event(now, "focus.started", &focus, None)?;
        Ok(CommandResult::FocusUpdated {
            focus: Some(focus),
            seq,
        })
    }

    fn cmd_focus_extend(
        &mut self,
        now: DateTime<Utc>,
        duration_expr: &str,
    ) -> CoreResult<CommandResult> {
        let mut focus = self
            .active_focus()?
            .ok_or_else(|| CoreError::NotFound("no active focus session to extend".into()))?;
        let add = time_parse::parse_duration(duration_expr)?;
        let max_end = now + Duration::hours(24);
        focus.ends_at = (focus.ends_at + add).min(max_end);

        self.conn.execute(
            "UPDATE focus_sessions SET ends_at = ?1 WHERE id = ?2",
            params![focus.ends_at.to_rfc3339(), focus.id.to_string()],
        )?;
        let seq = self.record_event(now, "focus.extended", &focus, None)?;
        Ok(CommandResult::FocusUpdated {
            focus: Some(focus),
            seq,
        })
    }

    fn cmd_focus_stop(&mut self, now: DateTime<Utc>) -> CoreResult<CommandResult> {
        self.conn.execute(
            "UPDATE focus_sessions SET status = 'ended' WHERE status = 'active'",
            [],
        )?;
        let seq = self.record_event(now, "focus.stopped", &serde_json::json!({}), None)?;
        Ok(CommandResult::FocusUpdated { focus: None, seq })
    }

    fn cmd_timer_start(
        &mut self,
        now: DateTime<Utc>,
        duration_expr: &str,
        label: Option<String>,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let dur = time_parse::parse_duration(duration_expr)?;
        let fires_at = now + dur;
        let label = label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Timer ({duration_expr})"));

        self.insert_alarm(now, AlarmKind::Timer, label, fires_at, None, sound, on_fire)
    }

    fn cmd_alarm_create(
        &mut self,
        now: DateTime<Utc>,
        at_expr: &str,
        label: Option<String>,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let parsed =
            time_parse::parse_when_with_offset(at_expr, now, self.clock.local_offset_secs())?;
        let label = label
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Alarm ({at_expr})"));

        self.insert_alarm(
            now,
            AlarmKind::Alarm,
            label,
            parsed.utc,
            parsed.floating_local,
            sound,
            on_fire,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_alarm(
        &mut self,
        now: DateTime<Utc>,
        kind: AlarmKind,
        label: String,
        fires_at: DateTime<Utc>,
        floating_local: Option<NaiveDateTime>,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let id = Uuid::now_v7();
        let short_id = self.next_short_id("alarms")?;
        let now_str = now.to_rfc3339();
        let floating_str = floating_local.map(format_floating_local);

        self.conn.execute(
            "INSERT INTO alarms
             (id, short_id, kind, task_id, label, fires_at, floating_local, remaining_ms, status, sound, hook_cmd, hook_cwd, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, NULL, 'armed', ?7, ?8, ?9, ?10, ?10)",
            params![
                id.to_string(),
                short_id,
                kind.as_str(),
                &label,
                fires_at.to_rfc3339(),
                floating_str,
                sound,
                on_fire.as_ref().map(|h| h.command.as_str()),
                on_fire.as_ref().and_then(|h| h.cwd.as_deref()),
                &now_str,
            ],
        )?;

        let alarm = self.get_alarm_by_uuid(id)?;
        let seq = self.record_event(now, "alarm.created", &alarm, None)?;
        Ok(CommandResult::AlarmUpdated { alarm, seq })
    }

    fn cmd_alarm_action(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        action: AlarmActionKind,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_alarm_uuid(&entity)?;
        let current = self.get_alarm_by_uuid(id)?;
        let now_str = now.to_rfc3339();

        match action {
            AlarmActionKind::Dismiss => {
                self.conn.execute(
                    "UPDATE alarms SET status = 'dismissed', remaining_ms = NULL, updated_at = ?1 WHERE id = ?2",
                    params![&now_str, id.to_string()],
                )?;
            }
            AlarmActionKind::Snooze { duration } => {
                let dur = time_parse::parse_duration(&duration)?;
                let new_fire = now + dur;
                self.conn.execute(
                    "UPDATE alarms SET status = 'armed', fires_at = ?1, floating_local = NULL, remaining_ms = NULL, updated_at = ?2 WHERE id = ?3",
                    params![new_fire.to_rfc3339(), &now_str, id.to_string()],
                )?;
            }
            AlarmActionKind::Pause => {
                if current.status != AlarmStatus::Armed {
                    return Err(CoreError::Conflict("only an armed timer/alarm can be paused".into()));
                }
                let remaining = current
                    .fires_at
                    .map(|f| (f - now).num_milliseconds().max(0))
                    .unwrap_or(0);
                self.conn.execute(
                    "UPDATE alarms SET status = 'paused', fires_at = NULL, floating_local = NULL, remaining_ms = ?1, updated_at = ?2 WHERE id = ?3",
                    params![remaining, &now_str, id.to_string()],
                )?;
            }
            AlarmActionKind::Resume => {
                if current.status != AlarmStatus::Paused {
                    return Err(CoreError::Conflict("only a paused timer/alarm can be resumed".into()));
                }
                let rem = current.remaining_ms.unwrap_or(0).max(1_000);
                let new_fire = now + Duration::milliseconds(rem);
                self.conn.execute(
                    "UPDATE alarms SET status = 'armed', fires_at = ?1, floating_local = NULL, remaining_ms = NULL, updated_at = ?2 WHERE id = ?3",
                    params![new_fire.to_rfc3339(), &now_str, id.to_string()],
                )?;
            }
        }

        let alarm = self.get_alarm_by_uuid(id)?;
        let seq = self.record_event(now, "alarm.updated", &alarm, None)?;
        Ok(CommandResult::AlarmUpdated { alarm, seq })
    }

    fn cmd_undo(&mut self, now: DateTime<Utc>) -> CoreResult<CommandResult> {
        let row: Option<(i64, String, String)> = self
            .conn
            .query_row(
                "SELECT seq, kind, inverse_json FROM events
                 WHERE undone = 0 AND inverse_json IS NOT NULL
                 ORDER BY seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let Some((target_seq, kind, inverse_json)) = row else {
            return Err(CoreError::NotFound("nothing to undo".into()));
        };

        let undo: UndoAction = serde_json::from_str(&inverse_json)?;
        let now_str = now.to_rfc3339();

        let description = match undo {
            UndoAction::DeleteTask { id } => {
                self.conn.execute("DELETE FROM tasks WHERE id = ?1", params![id.to_string()])?;
                format!("undid {kind}")
            }
            UndoAction::RestoreTaskStatus {
                id,
                prev_status,
                prev_completed_at,
            } => {
                self.conn.execute(
                    "UPDATE tasks SET status = ?1, completed_at = ?2, updated_at = ?3 WHERE id = ?4",
                    params![
                        prev_status.as_str(),
                        prev_completed_at.map(|d| d.to_rfc3339()),
                        &now_str,
                        id.to_string()
                    ],
                )?;
                format!("undid {kind}")
            }
            UndoAction::RestoreTaskText { id, prev_text } => {
                self.conn.execute(
                    "UPDATE tasks SET text = ?1, updated_at = ?2 WHERE id = ?3",
                    params![&prev_text, &now_str, id.to_string()],
                )?;
                format!("undid {kind}")
            }
        };

        self.conn.execute(
            "UPDATE events SET undone = 1 WHERE seq = ?1",
            params![target_seq],
        )?;
        let seq = self.record_event(
            now,
            "undo",
            &serde_json::json!({ "reverted_seq": target_seq }),
            None,
        )?;

        Ok(CommandResult::Undone { description, seq })
    }

    // -----------------------------------------------------------------------
    // Helpers & queries
    // -----------------------------------------------------------------------

    fn record_event<T: Serialize>(
        &self,
        now: DateTime<Utc>,
        kind: &str,
        payload: &T,
        inverse: Option<&UndoAction>,
    ) -> CoreResult<u64> {
        let payload_json = serde_json::to_string(payload)?;
        let inverse_json = inverse.map(serde_json::to_string).transpose()?;
        self.conn.execute(
            "INSERT INTO events (kind, payload_json, inverse_json, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![kind, payload_json, inverse_json, now.to_rfc3339()],
        )?;
        Ok(self.conn.last_insert_rowid() as u64)
    }

    fn next_short_id(&self, table: &str) -> CoreResult<i64> {
        let sql = format!("SELECT COALESCE(MAX(short_id), 0) + 1 FROM {table}");
        let next: i64 = self.conn.query_row(&sql, [], |row| row.get(0))?;
        Ok(next)
    }

    fn resolve_task_uuid(&self, entity: &EntityRef) -> CoreResult<Uuid> {
        let id_str: Option<String> = match entity {
            EntityRef::ShortId(short) => self
                .conn
                .query_row(
                    "SELECT id FROM tasks WHERE short_id = ?1",
                    params![short],
                    |row| row.get(0),
                )
                .optional()?,
            EntityRef::Uuid(u) => self
                .conn
                .query_row(
                    "SELECT id FROM tasks WHERE id = ?1",
                    params![u.to_string()],
                    |row| row.get(0),
                )
                .optional()?,
        };
        let s = id_str.ok_or_else(|| CoreError::NotFound(format!("task {:?} not found", entity)))?;
        parse_uuid(&s)
    }

    fn resolve_alarm_uuid(&self, entity: &EntityRef) -> CoreResult<Uuid> {
        let id_str: Option<String> = match entity {
            EntityRef::ShortId(short) => self
                .conn
                .query_row(
                    "SELECT id FROM alarms WHERE short_id = ?1",
                    params![short],
                    |row| row.get(0),
                )
                .optional()?,
            EntityRef::Uuid(u) => self
                .conn
                .query_row(
                    "SELECT id FROM alarms WHERE id = ?1",
                    params![u.to_string()],
                    |row| row.get(0),
                )
                .optional()?,
        };
        let s =
            id_str.ok_or_else(|| CoreError::NotFound(format!("alarm {:?} not found", entity)))?;
        parse_uuid(&s)
    }

    fn active_board_id(&self) -> CoreResult<Option<Uuid>> {
        let row: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM boards WHERE is_active = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        row.map(|s| parse_uuid(&s)).transpose()
    }

    fn active_board_name(&self) -> CoreResult<Option<String>> {
        let row: Option<String> = self
            .conn
            .query_row(
                "SELECT name FROM boards WHERE is_active = 1 LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(row)
    }

    fn find_board_id_by_name(&self, name: &str) -> CoreResult<Uuid> {
        let row: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM boards WHERE name = ?1 COLLATE NOCASE LIMIT 1",
                params![name.trim()],
                |row| row.get(0),
            )
            .optional()?;
        let s = row.ok_or_else(|| CoreError::NotFound(format!("board '{name}' not found")))?;
        parse_uuid(&s)
    }

    fn get_board_by_uuid(&self, id: Uuid) -> CoreResult<BoardView> {
        self.conn
            .query_row(
                "SELECT b.id, b.name, b.is_active,
                        (SELECT COUNT(*) FROM tasks t WHERE t.board_id = b.id AND t.status = 'pending')
                 FROM boards b WHERE b.id = ?1",
                params![id.to_string()],
                |row| {
                    Ok(BoardView {
                        id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                        name: row.get(1)?,
                        is_active: row.get::<_, i32>(2)? != 0,
                        pending_count: row.get(3)?,
                    })
                },
            )
            .map_err(CoreError::Db)
    }

    fn list_boards(&self) -> CoreResult<Vec<BoardView>> {
        let mut stmt = self.conn.prepare(
            "SELECT b.id, b.name, b.is_active,
                    (SELECT COUNT(*) FROM tasks t WHERE t.board_id = b.id AND t.status = 'pending')
             FROM boards b ORDER BY b.created_at ASC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(BoardView {
                    id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
                    name: row.get(1)?,
                    is_active: row.get::<_, i32>(2)? != 0,
                    pending_count: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn active_focus(&self) -> CoreResult<Option<FocusView>> {
        let row = self
            .conn
            .query_row(
                "SELECT id, name, started_at, ends_at FROM focus_sessions
                 WHERE status = 'active' ORDER BY started_at DESC LIMIT 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        match row {
            Some((id, name, started, ends)) => Ok(Some(FocusView {
                id: parse_uuid(&id)?,
                name,
                started_at: parse_dt(&started)?,
                ends_at: parse_dt(&ends)?,
            })),
            None => Ok(None),
        }
    }

    fn get_task_by_uuid(&self, id: Uuid) -> CoreResult<TaskView> {
        let row = self.conn.query_row(
            "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                    t.due_at, b.name, t.lane, t.created_at, t.completed_at
             FROM tasks t
             LEFT JOIN boards b ON b.id = t.board_id
             WHERE t.id = ?1",
            params![id.to_string()],
            row_to_task_view,
        )?;
        Ok(row)
    }

    fn list_tasks(
        &self,
        include_completed: bool,
        board_name: Option<&str>,
    ) -> CoreResult<Vec<TaskView>> {
        let status_clause = if include_completed {
            "t.status IN ('pending', 'completed')"
        } else {
            "t.status = 'pending'"
        };

        let mut tasks = Vec::new();
        if let Some(bname) = board_name {
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, b.name, t.lane, t.created_at, t.completed_at
                 FROM tasks t
                 JOIN boards b ON b.id = t.board_id
                 WHERE {status_clause} AND b.name = ?1 COLLATE NOCASE
                 ORDER BY CASE t.lane WHEN 'now' THEN 0 ELSE 1 END, t.position ASC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map(params![bname], row_to_task_view)? {
                tasks.push(row?);
            }
        } else {
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, b.name, t.lane, t.created_at, t.completed_at
                 FROM tasks t
                 LEFT JOIN boards b ON b.id = t.board_id
                 WHERE {status_clause}
                 ORDER BY CASE t.lane WHEN 'now' THEN 0 ELSE 1 END, t.position ASC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map([], row_to_task_view)? {
                tasks.push(row?);
            }
        }
        Ok(tasks)
    }

    fn list_now_compact(
        &self,
        active_board: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<TaskCompact>> {
        let mut out = Vec::new();
        if let Some(bname) = active_board {
            let mut stmt = self.conn.prepare(
                "SELECT t.id, t.short_id, t.text, t.priority, t.due_at
                 FROM tasks t
                 JOIN boards b ON b.id = t.board_id
                 WHERE t.status = 'pending' AND t.lane = 'now' AND b.name = ?1 COLLATE NOCASE
                 ORDER BY t.position ASC LIMIT ?2",
            )?;
            for row in stmt.query_map(params![bname, limit as i64], row_to_task_compact)? {
                out.push(row?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT t.id, t.short_id, t.text, t.priority, t.due_at
                 FROM tasks t
                 WHERE t.status = 'pending' AND t.lane = 'now'
                 ORDER BY t.position ASC LIMIT ?1",
            )?;
            for row in stmt.query_map(params![limit as i64], row_to_task_compact)? {
                out.push(row?);
            }
        }
        Ok(out)
    }

    fn get_alarm_by_uuid(&self, id: Uuid) -> CoreResult<AlarmView> {
        let row = self.conn.query_row(
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound, hook_cmd, hook_cwd
             FROM alarms WHERE id = ?1",
            params![id.to_string()],
            row_to_alarm_view,
        )?;
        Ok(row)
    }

    fn list_alarms(&self, include_dismissed: bool) -> CoreResult<Vec<AlarmView>> {
        let sql = if include_dismissed {
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound, hook_cmd, hook_cwd
             FROM alarms ORDER BY COALESCE(fires_at, updated_at) ASC"
        } else {
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound, hook_cmd, hook_cwd
             FROM alarms WHERE status != 'dismissed' ORDER BY COALESCE(fires_at, updated_at) ASC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt
            .query_map([], row_to_alarm_view)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn list_alarms_by_status(&self, status: AlarmStatus) -> CoreResult<Vec<AlarmView>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound, hook_cmd, hook_cwd
             FROM alarms WHERE status = ?1 ORDER BY fires_at ASC",
        )?;
        let rows = stmt
            .query_map(params![status.as_str()], row_to_alarm_view)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

fn row_to_task_view(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskView> {
    let id_str: String = row.get(0)?;
    let parent_str: Option<String> = row.get(2)?;
    let priority_str: String = row.get(5)?;
    let status_str: String = row.get(6)?;
    let due_str: Option<String> = row.get(7)?;
    let lane_str: String = row.get(9)?;
    let created_str: String = row.get(10)?;
    let completed_str: Option<String> = row.get(11)?;

    Ok(TaskView {
        id: Uuid::parse_str(&id_str).unwrap_or_default(),
        short_id: row.get(1)?,
        parent_id: parent_str.and_then(|s| Uuid::parse_str(&s).ok()),
        text: row.get(3)?,
        is_epic: row.get::<_, i32>(4)? != 0,
        priority: Priority::parse(&priority_str).unwrap_or(Priority::None),
        status: match status_str.as_str() {
            "completed" => TaskStatus::Completed,
            "removed" => TaskStatus::Removed,
            _ => TaskStatus::Pending,
        },
        due_at: due_str.and_then(|s| parse_dt(&s).ok()),
        board: row.get(8)?,
        lane: Lane::parse(&lane_str).unwrap_or(Lane::Now),
        created_at: parse_dt(&created_str).unwrap_or_else(|_| Utc::now()),
        completed_at: completed_str.and_then(|s| parse_dt(&s).ok()),
    })
}

fn row_to_task_compact(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskCompact> {
    let id_str: String = row.get(0)?;
    let priority_str: String = row.get(3)?;
    let due_str: Option<String> = row.get(4)?;
    Ok(TaskCompact {
        id: Uuid::parse_str(&id_str).unwrap_or_default(),
        short_id: row.get(1)?,
        text: row.get(2)?,
        priority: Priority::parse(&priority_str).unwrap_or(Priority::None),
        due_at: due_str.and_then(|s| parse_dt(&s).ok()),
    })
}

fn row_to_alarm_view(row: &rusqlite::Row<'_>) -> rusqlite::Result<AlarmView> {
    let id_str: String = row.get(0)?;
    let kind_str: String = row.get(2)?;
    let task_str: Option<String> = row.get(3)?;
    let fires_str: Option<String> = row.get(5)?;
    let status_str: String = row.get(7)?;
    let hook_cmd: Option<String> = row.get(9)?;
    let hook_cwd: Option<String> = row.get(10)?;

    Ok(AlarmView {
        id: Uuid::parse_str(&id_str).unwrap_or_default(),
        short_id: row.get(1)?,
        kind: match kind_str.as_str() {
            "timer" => AlarmKind::Timer,
            "alarm" => AlarmKind::Alarm,
            _ => AlarmKind::Reminder,
        },
        task_id: task_str.and_then(|s| Uuid::parse_str(&s).ok()),
        label: row.get(4)?,
        fires_at: fires_str.and_then(|s| parse_dt(&s).ok()),
        remaining_ms: row.get(6)?,
        status: match status_str.as_str() {
            "paused" => AlarmStatus::Paused,
            "ringing" => AlarmStatus::Ringing,
            "dismissed" => AlarmStatus::Dismissed,
            _ => AlarmStatus::Armed,
        },
        sound: row.get(8)?,
        on_fire: hook_cmd.map(|command| HookSpec {
            command,
            cwd: hook_cwd,
        }),
    })
}

fn parse_uuid(s: &str) -> CoreResult<Uuid> {
    Uuid::parse_str(s).map_err(|e| CoreError::InvalidInput(format!("corrupt uuid '{s}': {e}")))
}

fn parse_dt(s: &str) -> CoreResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| CoreError::InvalidInput(format!("corrupt datetime '{s}': {e}")))
}

fn format_floating_local(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn parse_floating_local(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::FixedClock;

    fn setup() -> (Core, Arc<FixedClock>) {
        let t0 = DateTime::parse_from_rfc3339("2026-12-06T09:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let clock = Arc::new(FixedClock::new(t0));
        let core = Core::open_in_memory(clock.clone()).unwrap();
        (core, clock)
    }

    #[test]
    fn task_lifecycle_and_undo() {
        let (mut core, _) = setup();

        let created = core
            .execute(Command::TaskCreate {
                text: "Ship v2 slice".into(),
                parent: None,
                is_epic: false,
                priority: Priority::High,
                due: Some("30m".into()),
                board: None,
                lane: Lane::Now,
                off_board: false,
                sound: None,
                on_fire: Some(HookSpec {
                    command: "echo shipped".into(),
                    cwd: None,
                }),
            })
            .unwrap();
        assert_eq!(created.summary.pending_count, 1);
        assert!(created.summary.next_alarm.is_some());

        core.execute(Command::TaskComplete {
            id: EntityRef::ShortId(1),
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 0);

        core.execute(Command::Undo).unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 1);
    }

    #[test]
    fn timer_pause_resume_fire_snooze_dismiss() {
        let (mut core, clock) = setup();

        core.execute(Command::TimerStart {
            duration: "10m".into(),
            label: Some("oven".into()),
            sound: None,
            on_fire: Some(HookSpec {
                command: "echo ding".into(),
                cwd: Some("/tmp".into()),
            }),
        })
        .unwrap();

        clock.advance(Duration::minutes(4));
        let paused = core
            .execute(Command::AlarmAction {
                id: EntityRef::ShortId(1),
                action: AlarmActionKind::Pause,
            })
            .unwrap();
        assert!(paused.summary.next_alarm.is_none());

        clock.advance(Duration::minutes(20)); // time passes while paused
        assert!(core.process_due().unwrap().triggered_alarms.is_empty());

        core.execute(Command::AlarmAction {
            id: EntityRef::ShortId(1),
            action: AlarmActionKind::Resume,
        })
        .unwrap();

        clock.advance(Duration::minutes(6));
        let due = core.process_due().unwrap();
        assert_eq!(due.triggered_alarms.len(), 1);
        assert_eq!(due.triggered_alarms[0].label, "oven");
        assert_eq!(
            due.triggered_alarms[0].on_fire.as_ref().unwrap().command,
            "echo ding"
        );
        assert_eq!(core.status_summary().unwrap().ringing_alarms.len(), 1);

        core.execute(Command::AlarmAction {
            id: EntityRef::ShortId(1),
            action: AlarmActionKind::Snooze {
                duration: "5m".into(),
            },
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().ringing_alarms.len(), 0);
        assert!(core.status_summary().unwrap().next_alarm.is_some());

        core.execute(Command::AlarmAction {
            id: EntityRef::ShortId(1),
            action: AlarmActionKind::Dismiss,
        })
        .unwrap();
        assert!(core.status_summary().unwrap().next_alarm.is_none());
    }

    #[test]
    fn missed_alarms_and_expired_focus_recover_once_after_sleep_jump() {
        let (mut core, clock) = setup();

        core.execute(Command::TaskCreate {
            text: "Standup".into(),
            parent: None,
            is_epic: false,
            priority: Priority::High,
            due: Some("10m".into()),
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        })
        .unwrap();
        core.execute(Command::TimerStart {
            duration: "20m".into(),
            label: Some("tea".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();
        core.execute(Command::TimerStart {
            duration: "4h".into(),
            label: Some("future".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();
        core.execute(Command::FocusStart {
            duration: "25m".into(),
            name: Some("Deep work".into()),
        })
        .unwrap();

        // Simulate host suspend for 2 hours.
        clock.advance(Duration::hours(2));

        let due = core.process_due().unwrap();
        assert_eq!(due.triggered_alarms.len(), 2);
        assert_eq!(due.triggered_alarms[0].label, "Standup");
        assert_eq!(due.triggered_alarms[1].label, "tea");
        assert_eq!(due.ended_focus.len(), 1);
        assert_eq!(due.ended_focus[0].name, "Deep work");

        // Second pass immediately after wake must NOT produce duplicate notifications.
        let second = core.process_due().unwrap();
        assert!(second.triggered_alarms.is_empty());
        assert!(second.ended_focus.is_empty());
        assert!(second.events.is_empty());

        let summary = core.status_summary().unwrap();
        assert_eq!(summary.ringing_alarms.len(), 2);
        assert!(summary.active_focus.is_none());
        assert_eq!(summary.next_alarm.unwrap().label, "future");
    }

    #[test]
    fn floating_local_alarm_tracks_dst_shift_while_utc_timer_stays_anchored() {
        // 2026-03-29T00:00:00Z in CET (+01:00) == 01:00 local time.
        let t0 = DateTime::parse_from_rfc3339("2026-03-29T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let clock = Arc::new(FixedClock::with_offset(t0, 3600));
        let mut core = Core::open_in_memory(clock.clone()).unwrap();

        // Wall-clock alarm at 08:00 local -> initially 07:00Z.
        core.execute(Command::AlarmCreate {
            at: "08:00".into(),
            label: Some("Wake up".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();

        // Task reminder at 08:00 local -> initially 07:00Z.
        core.execute(Command::TaskCreate {
            text: "Morning pill".into(),
            parent: None,
            is_epic: false,
            priority: Priority::None,
            due: Some("08:00".into()),
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        })
        .unwrap();

        // Countdown timer for 7h -> exact UTC instant 07:00Z.
        core.execute(Command::TimerStart {
            duration: "7h".into(),
            label: Some("7h timer".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();

        // Spring-forward DST happens at 01:00Z: offset moves from +01:00 to +02:00 (CEST).
        clock.advance(Duration::hours(2)); // 02:00Z (04:00 CEST)
        clock.set_offset_secs(7200);

        let due_at_02z = core.process_due().unwrap();
        assert!(due_at_02z.triggered_alarms.is_empty());
        // StateChanged emitted because floating alarms shifted their UTC fires_at.
        assert_eq!(due_at_02z.events.len(), 1);

        // At 06:00Z (== 08:00 CEST), both floating alarms must fire, while the 7h UTC timer must NOT.
        clock.advance(Duration::hours(4)); // 06:00Z
        let due_at_06z = core.process_due().unwrap();
        let labels: Vec<&str> = due_at_06z
            .triggered_alarms
            .iter()
            .map(|a| a.label.as_str())
            .collect();
        assert_eq!(labels.len(), 2);
        assert!(labels.contains(&"Wake up"));
        assert!(labels.contains(&"Morning pill"));

        // Task due_at also stayed synced to 06:00Z.
        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskList {
                include_completed: false,
                board: None,
                all_boards: true,
            })
            .unwrap()
        else {
            unreachable!();
        };
        assert_eq!(
            tasks[0].due_at,
            Some(
                DateTime::parse_from_rfc3339("2026-03-29T06:00:00Z")
                    .unwrap()
                    .with_timezone(&Utc)
            )
        );

        // At 07:00Z, the exact-duration 7h countdown timer finally fires.
        clock.advance(Duration::hours(1)); // 07:00Z
        let due_at_07z = core.process_due().unwrap();
        assert_eq!(due_at_07z.triggered_alarms.len(), 1);
        assert_eq!(due_at_07z.triggered_alarms[0].label, "7h timer");
    }
}
