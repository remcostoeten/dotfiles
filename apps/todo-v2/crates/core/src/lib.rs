pub mod clock;
pub mod error;
pub mod recurrence;
#[cfg(feature = "sqlite")]
pub mod schema;
pub mod time_parse;

#[cfg(feature = "sqlite")]
mod sqlite_engine {
use crate::clock::{Clock, SystemClock};
use crate::error::{CoreError, CoreResult};
use crate::recurrence::Recurrence;
use crate::schema;
use crate::time_parse;
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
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

#[derive(Debug, Default)]
struct AlarmCarryMeta {
    floating_local: Option<String>,
    sound: Option<String>,
    hook_cmd: Option<String>,
    hook_cwd: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TaskStatusSnapshot {
    id: Uuid,
    status: TaskStatus,
    completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TaskSnapshot {
    id: Uuid,
    short_id: i64,
    parent_id: Option<Uuid>,
    text: String,
    is_epic: bool,
    priority: Priority,
    status: TaskStatus,
    due_at: Option<DateTime<Utc>>,
    board_id: Option<Uuid>,
    board_ids: Vec<Uuid>,
    lane: Lane,
    position: i64,
    hidden: bool,
    recurrence: Option<String>,
    focus_session_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum UndoAction {
    DeleteTask {
        id: Uuid,
    },
    RestoreTask {
        snapshot: Box<TaskSnapshot>,
    },
    SetTaskStatuses {
        states: Vec<TaskStatusSnapshot>,
    },
    SetTaskText {
        id: Uuid,
        text: String,
    },
    SetTaskHidden {
        id: Uuid,
        hidden: bool,
    },
    SetTaskEpic {
        id: Uuid,
        is_epic: bool,
    },
    SetTaskPlacement {
        id: Uuid,
        parent_id: Option<Uuid>,
        board_id: Option<Uuid>,
        board_ids: Vec<Uuid>,
        lane: Lane,
    },
    SetTaskPositions {
        positions: Vec<(Uuid, i64)>,
    },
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
                repeat,
                board,
                lane,
                off_board,
                sound,
                on_fire,
            } => self.cmd_task_create(
                now, text, parent, is_epic, priority, due, repeat, board, lane, off_board, sound,
                on_fire,
            )?,
            Command::TaskComplete { id } => {
                self.cmd_task_set_status(now, id, TaskStatus::Completed)?
            }
            Command::TaskDelete { id } => self.cmd_task_delete(now, id)?,
            Command::TaskRestore { id } => {
                self.cmd_task_set_status(now, id, TaskStatus::Pending)?
            }
            Command::TaskEdit { id, text } => self.cmd_task_edit(now, id, text)?,
            Command::TaskSnooze { id, until } => self.cmd_task_snooze(now, id, &until)?,
            Command::TaskMove {
                id,
                parent,
                clear_parent,
                board,
                add_board,
                remove_board,
                lane,
            } => self.cmd_task_move(
                now,
                id,
                parent,
                clear_parent,
                board,
                add_board,
                remove_board,
                lane,
            )?,
            Command::TaskReorder { id, placement } => {
                self.cmd_task_reorder(now, id, placement)?
            }
            Command::TaskSetHidden { id, hidden } => {
                self.cmd_task_set_hidden(now, id, hidden)?
            }
            Command::TaskSetEpic { id, is_epic } => self.cmd_task_set_epic(now, id, is_epic)?,
            Command::BoardCreate { name, activate } => {
                self.cmd_board_create(now, &name, activate)?
            }
            Command::BoardUse { name } => self.cmd_board_use(now, name.as_deref())?,
            Command::FocusStart {
                duration,
                name,
                group_epic,
            } => self.cmd_focus_start(now, &duration, name.as_deref(), group_epic)?,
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
                repeat,
                sound,
                on_fire,
            } => self.cmd_alarm_create(now, &at, label, repeat, sound, on_fire)?,
            Command::AlarmAction { id, action } => self.cmd_alarm_action(now, id, action)?,
            Command::Undo => self.cmd_undo(now)?,
            Command::Redo => self.cmd_redo(now)?,
            Command::ConfigSet { key, value } => self.cmd_config_set(now, &key, value)?,
            Command::TypoSet { from, to } => self.cmd_typo_set(now, &from, &to)?,
            Command::TypoRemove { from } => self.cmd_typo_remove(now, &from)?,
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
                include_hidden,
                board,
                all_boards,
            } => {
                let active_board = self.active_board_name()?;
                let board_filter = if all_boards {
                    None
                } else {
                    board.or_else(|| active_board.clone())
                };
                let tasks = self.list_tasks(
                    include_completed,
                    include_hidden,
                    board_filter.as_deref(),
                )?;
                Ok(QueryResult::TaskList {
                    tasks,
                    active_board,
                })
            }
            Query::TaskSearch {
                query,
                include_archive,
                overdue,
                upcoming,
            } => {
                let active_board = self.active_board_name()?;
                let tasks = self.search_tasks(&query, include_archive, overdue, upcoming)?;
                Ok(QueryResult::TaskList {
                    tasks,
                    active_board,
                })
            }
            Query::ArchiveList {
                done,
                removed,
                since,
                until,
                limit,
            } => {
                let active_board = self.active_board_name()?;
                let tasks = self.list_archive(
                    done,
                    removed,
                    since.as_deref(),
                    until.as_deref(),
                    limit,
                )?;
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
            Query::ConfigList => Ok(QueryResult::ConfigList {
                entries: self.list_config()?,
            }),
            Query::TypoList => Ok(QueryResult::TypoList {
                entries: self.list_typos()?,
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
    /// and ends expired focus sessions (grouping session tasks into an epic if enabled).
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
            self.record_event(now, "alarm.ringing", &alarm, None, None, false)?;
            events.push(Event::AlarmRinging {
                alarm: alarm.clone(),
            });
            triggered_alarms.push(alarm);
        }

        let mut fstmt = self.conn.prepare(
            "SELECT id, name, board_id, started_at, ends_at, group_epic FROM focus_sessions
             WHERE status = 'active' AND ends_at <= ?1",
        )?;
        let due_focus_rows: Vec<(FocusView, Option<Uuid>, bool)> = fstmt
            .query_map(params![&now_str], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i32>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|(id, name, board_id, started, ends, group_epic)| {
                let view = FocusView {
                    id: parse_uuid(&id).ok()?,
                    name,
                    started_at: parse_dt(&started).ok()?,
                    ends_at: parse_dt(&ends).ok()?,
                };
                let b_uuid = board_id.and_then(|s| parse_uuid(&s).ok());
                Some((view, b_uuid, group_epic != 0))
            })
            .collect();
        drop(fstmt);

        let mut ended_focus = Vec::new();
        for (focus, board_id, group_epic) in due_focus_rows {
            self.conn.execute(
                "UPDATE focus_sessions SET status = 'ended' WHERE id = ?1",
                params![focus.id.to_string()],
            )?;
            if group_epic {
                self.finalize_focus_epic(now, focus.id, &focus.name, board_id)?;
            }
            self.record_event(now, "focus.ended", &focus, None, None, false)?;
            events.push(Event::FocusEnded {
                focus: focus.clone(),
            });
            ended_focus.push(focus);
        }

        if shifted > 0 || !triggered_alarms.is_empty() || !ended_focus.is_empty() {
            let summary = self.status_summary()?;
            events.push(Event::StateChanged {
                seq: summary.seq,
                summary,
            });
        }

        Ok(DueOutcome {
            triggered_alarms,
            ended_focus,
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
             WHERE status = 'pending' AND hidden = 0 AND due_at IS NOT NULL AND due_at < ?1",
            params![&now_str],
            |row| row.get(0),
        )?;

        let pending_count: u32 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE status = 'pending' AND hidden = 0",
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
        repeat: Option<String>,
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

        let canonical_repeat = match repeat.as_deref() {
            Some(r) => Some(Recurrence::parse(r)?.canonical()),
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
        } else if let Some(pid) = parent_id {
            self.task_board_id(pid)?.or(self.active_board_id()?)
        } else {
            self.active_board_id()?
        };

        let focus_session_id = self.active_focus()?.map(|f| f.id);

        let id = Uuid::now_v7();
        let short_id = self.next_short_id("tasks")?;
        let now_str = now.to_rfc3339();
        let due_str = due_at.map(|d| d.to_rfc3339());

        self.conn.execute(
            "INSERT INTO tasks
             (id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id, lane,
              position, hidden, recurrence, focus_session_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?9, ?10, 0, ?11, ?12, ?13, ?13)",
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
                &canonical_repeat,
                focus_session_id.map(|u| u.to_string()),
                &now_str,
            ],
        )?;

        if let Some(bid) = board_id {
            self.conn.execute(
                "INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![bid.to_string(), id.to_string(), lane.as_str(), short_id],
            )?;
        }

        // Automatically arm a reminder alarm when a due date is supplied.
        if let Some(fires_at) = due_at {
            let alarm_id = Uuid::now_v7();
            let alarm_short = self.next_short_id("alarms")?;
            self.conn.execute(
                "INSERT INTO alarms
                 (id, short_id, kind, task_id, label, fires_at, floating_local, status, sound,
                  recurrence, hook_cmd, hook_cwd, created_at, updated_at)
                 VALUES (?1, ?2, 'reminder', ?3, ?4, ?5, ?6, 'armed', ?7, ?8, ?9, ?10, ?11, ?11)",
                params![
                    alarm_id.to_string(),
                    alarm_short,
                    id.to_string(),
                    &text,
                    fires_at.to_rfc3339(),
                    floating_str,
                    sound,
                    &canonical_repeat,
                    on_fire.as_ref().map(|h| h.command.as_str()),
                    on_fire.as_ref().and_then(|h| h.cwd.as_deref()),
                    &now_str,
                ],
            )?;
        }

        let snapshot = self.snapshot_task(id)?;
        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.created",
            &task,
            Some(&UndoAction::DeleteTask { id }),
            Some(&UndoAction::RestoreTask {
                snapshot: Box::new(snapshot),
            }),
            true,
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
        let affected_ids = if new_status == TaskStatus::Completed {
            self.collect_subtree_ids(id)?
        } else {
            vec![id]
        };

        let mut prev_states = Vec::with_capacity(affected_ids.len());
        let mut next_states = Vec::with_capacity(affected_ids.len());
        let completed_at_opt = if new_status == TaskStatus::Completed {
            Some(now)
        } else {
            None
        };
        let completed_str = completed_at_opt.map(|d| d.to_rfc3339());
        let now_str = now.to_rfc3339();

        // Capture recurrence details before dismissing linked alarms.
        let root_prev = self.get_task_by_uuid(id)?;
        let root_alarm_meta: Option<AlarmCarryMeta> = self
            .conn
            .query_row(
                "SELECT floating_local, sound, hook_cmd, hook_cwd FROM alarms
                 WHERE task_id = ?1 ORDER BY updated_at DESC LIMIT 1",
                params![id.to_string()],
                |r| {
                    Ok(AlarmCarryMeta {
                        floating_local: r.get(0)?,
                        sound: r.get(1)?,
                        hook_cmd: r.get(2)?,
                        hook_cwd: r.get(3)?,
                    })
                },
            )
            .optional()?;

        for tid in &affected_ids {
            let t = self.get_task_by_uuid(*tid)?;
            prev_states.push(TaskStatusSnapshot {
                id: *tid,
                status: t.status,
                completed_at: t.completed_at,
            });
            next_states.push(TaskStatusSnapshot {
                id: *tid,
                status: new_status,
                completed_at: completed_at_opt,
            });

            self.conn.execute(
                "UPDATE tasks SET status = ?1, updated_at = ?2, completed_at = ?3 WHERE id = ?4",
                params![new_status.as_str(), &now_str, &completed_str, tid.to_string()],
            )?;

            if new_status != TaskStatus::Pending {
                self.conn.execute(
                    "UPDATE alarms SET status = 'dismissed', updated_at = ?1
                     WHERE task_id = ?2 AND status IN ('armed', 'ringing', 'paused')",
                    params![&now_str, tid.to_string()],
                )?;
            }
        }

        // If completing a recurring task, spawn its next scheduled occurrence cleanly.
        if new_status == TaskStatus::Completed
            && root_prev.status != TaskStatus::Completed
            && let Some(ref rec_str) = root_prev.recurrence
            && let Ok(rule) = Recurrence::parse(rec_str)
        {
            self.spawn_next_recurring_task(now, &root_prev, &rule, root_alarm_meta)?;
        }

        let task = self.get_task_by_uuid(id)?;
        let kind = match new_status {
            TaskStatus::Pending => "task.restored",
            TaskStatus::Completed => "task.completed",
            TaskStatus::Removed => "task.deleted",
        };
        let seq = self.record_event(
            now,
            kind,
            &task,
            Some(&UndoAction::SetTaskStatuses {
                states: prev_states,
            }),
            Some(&UndoAction::SetTaskStatuses {
                states: next_states,
            }),
            true,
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
        let affected_ids = self.collect_subtree_ids(id)?;
        let now_str = now.to_rfc3339();

        let mut prev_states = Vec::with_capacity(affected_ids.len());
        let mut next_states = Vec::with_capacity(affected_ids.len());

        for tid in &affected_ids {
            let t = self.get_task_by_uuid(*tid)?;
            prev_states.push(TaskStatusSnapshot {
                id: *tid,
                status: t.status,
                completed_at: t.completed_at,
            });
            next_states.push(TaskStatusSnapshot {
                id: *tid,
                status: TaskStatus::Removed,
                completed_at: t.completed_at,
            });

            self.conn.execute(
                "UPDATE tasks SET status = 'removed', updated_at = ?1 WHERE id = ?2",
                params![&now_str, tid.to_string()],
            )?;
            self.conn.execute(
                "UPDATE alarms SET status = 'dismissed', updated_at = ?1
                 WHERE task_id = ?2 AND status IN ('armed', 'ringing', 'paused')",
                params![&now_str, tid.to_string()],
            )?;
        }

        let seq = self.record_event(
            now,
            "task.deleted",
            &prev,
            Some(&UndoAction::SetTaskStatuses {
                states: prev_states,
            }),
            Some(&UndoAction::SetTaskStatuses {
                states: next_states,
            }),
            true,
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
            Some(&UndoAction::SetTaskText {
                id,
                text: prev.text,
            }),
            Some(&UndoAction::SetTaskText { id, text }),
            true,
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
                 (id, short_id, kind, task_id, label, fires_at, floating_local, status, recurrence, created_at, updated_at)
                 VALUES (?1, ?2, 'reminder', ?3, ?4, ?5, ?6, 'armed', ?7, ?8, ?8)",
                params![
                    alarm_id.to_string(),
                    alarm_short,
                    id.to_string(),
                    &task.text,
                    &due_str,
                    &floating_str,
                    &task.recurrence,
                    &now_str,
                ],
            )?;
        }

        let seq = self.record_event(now, "task.snoozed", &task, None, None, false)?;
        Ok(CommandResult::TaskUpdated { task, seq })
    }

    #[allow(clippy::too_many_arguments)]
    fn cmd_task_move(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        parent: Option<EntityRef>,
        clear_parent: bool,
        board: Option<String>,
        add_board: Option<String>,
        remove_board: Option<String>,
        lane: Option<Lane>,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let prev_snap = self.snapshot_task(id)?;
        let now_str = now.to_rfc3339();

        let new_parent = if clear_parent {
            None
        } else if let Some(p_ref) = parent {
            let pid = self.resolve_task_uuid(&p_ref)?;
            let subtree = self.collect_subtree_ids(id)?;
            if subtree.contains(&pid) {
                return Err(CoreError::Conflict(
                    "cannot move a task under itself or one of its descendants".into(),
                ));
            }
            Some(pid)
        } else {
            prev_snap.parent_id
        };

        let new_lane = lane.unwrap_or(prev_snap.lane);
        let mut new_board_id = prev_snap.board_id;
        let mut new_board_ids = prev_snap.board_ids.clone();

        if let Some(ref bname) = board {
            let bid = self.find_board_id_by_name(bname)?;
            new_board_id = Some(bid);
            new_board_ids = vec![bid];
        }
        if let Some(ref bname) = add_board {
            let bid = self.find_board_id_by_name(bname)?;
            if !new_board_ids.contains(&bid) {
                new_board_ids.push(bid);
            }
            if new_board_id.is_none() {
                new_board_id = Some(bid);
            }
        }
        if let Some(ref bname) = remove_board {
            let bid = self.find_board_id_by_name(bname)?;
            new_board_ids.retain(|b| *b != bid);
            if new_board_id == Some(bid) {
                new_board_id = new_board_ids.first().copied();
            }
        }

        self.apply_task_placement(id, new_parent, new_board_id, &new_board_ids, new_lane, &now_str)?;

        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.moved",
            &task,
            Some(&UndoAction::SetTaskPlacement {
                id,
                parent_id: prev_snap.parent_id,
                board_id: prev_snap.board_id,
                board_ids: prev_snap.board_ids,
                lane: prev_snap.lane,
            }),
            Some(&UndoAction::SetTaskPlacement {
                id,
                parent_id: new_parent,
                board_id: new_board_id,
                board_ids: new_board_ids,
                lane: new_lane,
            }),
            true,
        )?;
        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_task_reorder(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        placement: ReorderPlacement,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let task_snap = self.snapshot_task(id)?;

        // Collect all pending siblings in the same parent & lane ordered by current position.
        let mut siblings: Vec<(Uuid, i64)> = if let Some(pid) = task_snap.parent_id {
            let mut stmt = self.conn.prepare(
                "SELECT id, position FROM tasks
                 WHERE parent_id = ?1 AND lane = ?2 AND status = 'pending'
                 ORDER BY position ASC, short_id ASC",
            )?;
            let rows = stmt
                .query_map(params![pid.to_string(), task_snap.lane.as_str()], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows.into_iter()
                .filter_map(|(s, p)| parse_uuid(&s).ok().map(|u| (u, p)))
                .collect()
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, position FROM tasks
                 WHERE parent_id IS NULL AND lane = ?1 AND status = 'pending'
                 ORDER BY position ASC, short_id ASC",
            )?;
            let rows = stmt
                .query_map(params![task_snap.lane.as_str()], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows.into_iter()
                .filter_map(|(s, p)| parse_uuid(&s).ok().map(|u| (u, p)))
                .collect()
        };

        let prev_positions = siblings.clone();
        let Some(cur_idx) = siblings.iter().position(|(u, _)| *u == id) else {
            return Err(CoreError::Conflict("only pending tasks can be reordered".into()));
        };
        let item = siblings.remove(cur_idx);

        let target_idx = match placement {
            ReorderPlacement::Top => 0,
            ReorderPlacement::Bottom => siblings.len(),
            ReorderPlacement::Before(ref target_ref) => {
                let tid = self.resolve_task_uuid(target_ref)?;
                siblings
                    .iter()
                    .position(|(u, _)| *u == tid)
                    .ok_or_else(|| CoreError::NotFound("target sibling not found in same scope".into()))?
            }
            ReorderPlacement::After(ref target_ref) => {
                let tid = self.resolve_task_uuid(target_ref)?;
                siblings
                    .iter()
                    .position(|(u, _)| *u == tid)
                    .map(|idx| idx + 1)
                    .ok_or_else(|| CoreError::NotFound("target sibling not found in same scope".into()))?
            }
        };
        siblings.insert(target_idx, item);

        let new_positions: Vec<(Uuid, i64)> = siblings
            .into_iter()
            .enumerate()
            .map(|(idx, (u, _))| (u, (idx as i64 + 1) * 10))
            .collect();

        let now_str = now.to_rfc3339();
        for (u, pos) in &new_positions {
            self.conn.execute(
                "UPDATE tasks SET position = ?1, updated_at = ?2 WHERE id = ?3",
                params![pos, &now_str, u.to_string()],
            )?;
            self.conn.execute(
                "UPDATE board_items SET position = ?1 WHERE task_id = ?2",
                params![pos, u.to_string()],
            )?;
        }

        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.reordered",
            &task,
            Some(&UndoAction::SetTaskPositions {
                positions: prev_positions,
            }),
            Some(&UndoAction::SetTaskPositions {
                positions: new_positions,
            }),
            true,
        )?;
        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_task_set_hidden(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        hidden: bool,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let prev = self.get_task_by_uuid(id)?;
        let now_str = now.to_rfc3339();
        self.conn.execute(
            "UPDATE tasks SET hidden = ?1, updated_at = ?2 WHERE id = ?3",
            params![hidden as i32, &now_str, id.to_string()],
        )?;
        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            if hidden { "task.hidden" } else { "task.unhidden" },
            &task,
            Some(&UndoAction::SetTaskHidden {
                id,
                hidden: prev.hidden,
            }),
            Some(&UndoAction::SetTaskHidden { id, hidden }),
            true,
        )?;
        Ok(CommandResult::TaskUpdated { task, seq })
    }

    fn cmd_task_set_epic(
        &mut self,
        now: DateTime<Utc>,
        entity: EntityRef,
        is_epic: bool,
    ) -> CoreResult<CommandResult> {
        let id = self.resolve_task_uuid(&entity)?;
        let prev = self.get_task_by_uuid(id)?;
        let now_str = now.to_rfc3339();
        self.conn.execute(
            "UPDATE tasks SET is_epic = ?1, updated_at = ?2 WHERE id = ?3",
            params![is_epic as i32, &now_str, id.to_string()],
        )?;
        let task = self.get_task_by_uuid(id)?;
        let seq = self.record_event(
            now,
            "task.epic_updated",
            &task,
            Some(&UndoAction::SetTaskEpic {
                id,
                is_epic: prev.is_epic,
            }),
            Some(&UndoAction::SetTaskEpic { id, is_epic }),
            true,
        )?;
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
        let seq = self.record_event(now, "board.created", &board, None, None, false)?;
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
        let seq = self.record_event(now, "board.active_changed", &board, None, None, false)?;
        Ok(CommandResult::BoardUpdated { board, seq })
    }

    fn cmd_focus_start(
        &mut self,
        now: DateTime<Utc>,
        duration_expr: &str,
        name: Option<&str>,
        group_epic: bool,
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
            "INSERT INTO focus_sessions (id, name, board_id, started_at, ends_at, status, group_epic)
             VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6)",
            params![
                id.to_string(),
                &label,
                board_id.map(|u| u.to_string()),
                now.to_rfc3339(),
                ends_at.to_rfc3339(),
                group_epic as i32,
            ],
        )?;

        let focus = FocusView {
            id,
            name: label,
            started_at: now,
            ends_at,
        };
        let seq = self.record_event(now, "focus.started", &focus, None, None, false)?;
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
        let seq = self.record_event(now, "focus.extended", &focus, None, None, false)?;
        Ok(CommandResult::FocusUpdated {
            focus: Some(focus),
            seq,
        })
    }

    fn cmd_focus_stop(&mut self, now: DateTime<Utc>) -> CoreResult<CommandResult> {
        let active_rows: Vec<(String, String, Option<String>, i32)> = {
            let mut stmt = self.conn.prepare(
                "SELECT id, name, board_id, group_epic FROM focus_sessions WHERE status = 'active'",
            )?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<Vec<_>, _>>()?
        };

        self.conn.execute(
            "UPDATE focus_sessions SET status = 'ended' WHERE status = 'active'",
            [],
        )?;

        for (id_s, name, board_s, group_epic) in active_rows {
            if group_epic != 0
                && let Ok(fid) = parse_uuid(&id_s)
            {
                let bid = board_s.and_then(|b| parse_uuid(&b).ok());
                self.finalize_focus_epic(now, fid, &name, bid)?;
            }
        }

        let seq = self.record_event(now, "focus.stopped", &serde_json::json!({}), None, None, false)?;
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

        self.insert_alarm(
            now,
            AlarmKind::Timer,
            label,
            fires_at,
            None,
            None,
            sound,
            on_fire,
        )
    }

    fn cmd_alarm_create(
        &mut self,
        now: DateTime<Utc>,
        at_expr: &str,
        label: Option<String>,
        repeat: Option<String>,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let parsed =
            time_parse::parse_when_with_offset(at_expr, now, self.clock.local_offset_secs())?;
        let canonical_repeat = match repeat.as_deref() {
            Some(r) => Some(Recurrence::parse(r)?.canonical()),
            None => None,
        };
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
            canonical_repeat,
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
        recurrence: Option<String>,
        sound: Option<String>,
        on_fire: Option<HookSpec>,
    ) -> CoreResult<CommandResult> {
        let id = Uuid::now_v7();
        let short_id = self.next_short_id("alarms")?;
        let now_str = now.to_rfc3339();
        let floating_str = floating_local.map(format_floating_local);

        self.conn.execute(
            "INSERT INTO alarms
             (id, short_id, kind, task_id, label, fires_at, floating_local, remaining_ms,
              status, sound, recurrence, hook_cmd, hook_cwd, created_at, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, NULL, 'armed', ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                id.to_string(),
                short_id,
                kind.as_str(),
                &label,
                fires_at.to_rfc3339(),
                floating_str,
                sound,
                recurrence,
                on_fire.as_ref().map(|h| h.command.as_str()),
                on_fire.as_ref().and_then(|h| h.cwd.as_deref()),
                &now_str,
            ],
        )?;

        let alarm = self.get_alarm_by_uuid(id)?;
        let seq = self.record_event(now, "alarm.created", &alarm, None, None, false)?;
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
                // If this alarm is recurring, re-arm it for the next occurrence instead of dismissing.
                if let Some(ref rec_str) = current.recurrence
                    && let Ok(rule) = Recurrence::parse(rec_str)
                {
                    let floating_str: Option<String> = self
                        .conn
                        .query_row(
                            "SELECT floating_local FROM alarms WHERE id = ?1",
                            params![id.to_string()],
                            |r| r.get(0),
                        )
                        .optional()?
                        .flatten();
                    let prev_floating = floating_str.as_deref().and_then(parse_floating_local);
                    let prev_utc = current.fires_at.unwrap_or(now);
                    let (next_utc, next_floating) = rule.next_after(
                        prev_utc,
                        prev_floating,
                        now,
                        self.clock.local_offset_secs(),
                    );
                    let next_floating_str = next_floating.map(format_floating_local);
                    self.conn.execute(
                        "UPDATE alarms
                         SET status = 'armed', fires_at = ?1, floating_local = ?2, remaining_ms = NULL, updated_at = ?3
                         WHERE id = ?4",
                        params![next_utc.to_rfc3339(), next_floating_str, &now_str, id.to_string()],
                    )?;
                } else {
                    self.conn.execute(
                        "UPDATE alarms SET status = 'dismissed', remaining_ms = NULL, updated_at = ?1 WHERE id = ?2",
                        params![&now_str, id.to_string()],
                    )?;
                }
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
                    return Err(CoreError::Conflict(
                        "only an armed timer/alarm can be paused".into(),
                    ));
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
                    return Err(CoreError::Conflict(
                        "only a paused timer/alarm can be resumed".into(),
                    ));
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
        let seq = self.record_event(now, "alarm.updated", &alarm, None, None, false)?;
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

        let action: UndoAction = serde_json::from_str(&inverse_json)?;
        self.apply_history_action(now, action)?;

        self.conn.execute(
            "UPDATE events SET undone = 1 WHERE seq = ?1",
            params![target_seq],
        )?;
        let seq = self.record_event(
            now,
            "undo",
            &serde_json::json!({ "reverted_seq": target_seq }),
            None,
            None,
            false,
        )?;

        Ok(CommandResult::Undone {
            description: format!("undid {kind}"),
            seq,
        })
    }

    fn cmd_redo(&mut self, now: DateTime<Utc>) -> CoreResult<CommandResult> {
        let row: Option<(i64, String, String)> = self
            .conn
            .query_row(
                "SELECT seq, kind, redo_json FROM events
                 WHERE undone = 1 AND redo_json IS NOT NULL
                 ORDER BY seq ASC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        let Some((target_seq, kind, redo_json)) = row else {
            return Err(CoreError::NotFound("nothing to redo".into()));
        };

        let action: UndoAction = serde_json::from_str(&redo_json)?;
        self.apply_history_action(now, action)?;

        self.conn.execute(
            "UPDATE events SET undone = 0 WHERE seq = ?1",
            params![target_seq],
        )?;
        let seq = self.record_event(
            now,
            "redo",
            &serde_json::json!({ "reapplied_seq": target_seq }),
            None,
            None,
            false,
        )?;

        Ok(CommandResult::Redone {
            description: format!("redid {kind}"),
            seq,
        })
    }

    fn cmd_config_set(
        &mut self,
        now: DateTime<Utc>,
        key: &str,
        value: Option<String>,
    ) -> CoreResult<CommandResult> {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err(CoreError::InvalidInput("config key cannot be empty".into()));
        }
        let now_str = now.to_rfc3339();
        if let Some(ref val) = value {
            self.conn.execute(
                "INSERT OR REPLACE INTO config (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![&key, val, &now_str],
            )?;
        } else {
            self.conn
                .execute("DELETE FROM config WHERE key = ?1", params![&key])?;
        }
        let seq = self.record_event(
            now,
            "config.updated",
            &serde_json::json!({ "key": key, "value": value }),
            None,
            None,
            false,
        )?;
        Ok(CommandResult::ConfigUpdated { key, value, seq })
    }

    fn cmd_typo_set(
        &mut self,
        now: DateTime<Utc>,
        from: &str,
        to: &str,
    ) -> CoreResult<CommandResult> {
        let wrong = from.trim().to_ascii_lowercase();
        let right = to.trim().to_ascii_lowercase();
        if wrong.is_empty() || right.is_empty() {
            return Err(CoreError::InvalidInput(
                "typo source and target cannot be empty".into(),
            ));
        }
        if wrong == right {
            return Err(CoreError::InvalidInput(
                "typo source and target must differ".into(),
            ));
        }
        self.conn.execute(
            "INSERT OR REPLACE INTO typos (wrong, right, created_at) VALUES (?1, ?2, ?3)",
            params![&wrong, &right, now.to_rfc3339()],
        )?;
        let seq = self.record_event(
            now,
            "typo.set",
            &serde_json::json!({ "from": wrong, "to": right }),
            None,
            None,
            false,
        )?;
        Ok(CommandResult::TypoUpdated { seq })
    }

    fn cmd_typo_remove(&mut self, now: DateTime<Utc>, from: &str) -> CoreResult<CommandResult> {
        let wrong = from.trim().to_ascii_lowercase();
        let removed = self.conn.execute(
            "DELETE FROM typos WHERE wrong = ?1 COLLATE NOCASE",
            params![&wrong],
        )?;
        if removed == 0 {
            return Err(CoreError::NotFound(format!("typo '{wrong}' not found")));
        }
        let seq = self.record_event(
            now,
            "typo.removed",
            &serde_json::json!({ "from": wrong }),
            None,
            None,
            false,
        )?;
        Ok(CommandResult::TypoUpdated { seq })
    }

    // -----------------------------------------------------------------------
    // Internal domain helpers
    // -----------------------------------------------------------------------

    fn apply_history_action(&mut self, now: DateTime<Utc>, action: UndoAction) -> CoreResult<()> {
        let now_str = now.to_rfc3339();
        match action {
            UndoAction::DeleteTask { id } => {
                self.conn
                    .execute("DELETE FROM tasks WHERE id = ?1", params![id.to_string()])?;
            }
            UndoAction::RestoreTask { snapshot } => {
                self.conn.execute(
                    "INSERT OR REPLACE INTO tasks
                     (id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id,
                      lane, position, hidden, recurrence, focus_session_id, created_at, updated_at, completed_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                    params![
                        snapshot.id.to_string(),
                        snapshot.short_id,
                        snapshot.parent_id.map(|u| u.to_string()),
                        &snapshot.text,
                        snapshot.is_epic as i32,
                        snapshot.priority.as_str(),
                        snapshot.status.as_str(),
                        snapshot.due_at.map(|d| d.to_rfc3339()),
                        snapshot.board_id.map(|u| u.to_string()),
                        snapshot.lane.as_str(),
                        snapshot.position,
                        snapshot.hidden as i32,
                        &snapshot.recurrence,
                        snapshot.focus_session_id.map(|u| u.to_string()),
                        snapshot.created_at.to_rfc3339(),
                        &now_str,
                        snapshot.completed_at.map(|d| d.to_rfc3339()),
                    ],
                )?;
                self.conn.execute(
                    "DELETE FROM board_items WHERE task_id = ?1",
                    params![snapshot.id.to_string()],
                )?;
                for bid in &snapshot.board_ids {
                    self.conn.execute(
                        "INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![
                            bid.to_string(),
                            snapshot.id.to_string(),
                            snapshot.lane.as_str(),
                            snapshot.position
                        ],
                    )?;
                }
            }
            UndoAction::SetTaskStatuses { states } => {
                for st in states {
                    self.conn.execute(
                        "UPDATE tasks SET status = ?1, completed_at = ?2, updated_at = ?3 WHERE id = ?4",
                        params![
                            st.status.as_str(),
                            st.completed_at.map(|d| d.to_rfc3339()),
                            &now_str,
                            st.id.to_string()
                        ],
                    )?;
                }
            }
            UndoAction::SetTaskText { id, text } => {
                self.conn.execute(
                    "UPDATE tasks SET text = ?1, updated_at = ?2 WHERE id = ?3",
                    params![&text, &now_str, id.to_string()],
                )?;
            }
            UndoAction::SetTaskHidden { id, hidden } => {
                self.conn.execute(
                    "UPDATE tasks SET hidden = ?1, updated_at = ?2 WHERE id = ?3",
                    params![hidden as i32, &now_str, id.to_string()],
                )?;
            }
            UndoAction::SetTaskEpic { id, is_epic } => {
                self.conn.execute(
                    "UPDATE tasks SET is_epic = ?1, updated_at = ?2 WHERE id = ?3",
                    params![is_epic as i32, &now_str, id.to_string()],
                )?;
            }
            UndoAction::SetTaskPlacement {
                id,
                parent_id,
                board_id,
                board_ids,
                lane,
            } => {
                self.apply_task_placement(id, parent_id, board_id, &board_ids, lane, &now_str)?;
            }
            UndoAction::SetTaskPositions { positions } => {
                for (u, pos) in positions {
                    self.conn.execute(
                        "UPDATE tasks SET position = ?1, updated_at = ?2 WHERE id = ?3",
                        params![pos, &now_str, u.to_string()],
                    )?;
                    self.conn.execute(
                        "UPDATE board_items SET position = ?1 WHERE task_id = ?2",
                        params![pos, u.to_string()],
                    )?;
                }
            }
        }
        Ok(())
    }

    fn apply_task_placement(
        &self,
        id: Uuid,
        parent_id: Option<Uuid>,
        board_id: Option<Uuid>,
        board_ids: &[Uuid],
        lane: Lane,
        now_str: &str,
    ) -> CoreResult<()> {
        let pos: i64 = self.conn.query_row(
            "SELECT position FROM tasks WHERE id = ?1",
            params![id.to_string()],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "UPDATE tasks SET parent_id = ?1, board_id = ?2, lane = ?3, updated_at = ?4 WHERE id = ?5",
            params![
                parent_id.map(|u| u.to_string()),
                board_id.map(|u| u.to_string()),
                lane.as_str(),
                now_str,
                id.to_string()
            ],
        )?;
        self.conn.execute(
            "DELETE FROM board_items WHERE task_id = ?1",
            params![id.to_string()],
        )?;
        for bid in board_ids {
            self.conn.execute(
                "INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![bid.to_string(), id.to_string(), lane.as_str(), pos],
            )?;
        }
        Ok(())
    }

    fn finalize_focus_epic(
        &mut self,
        now: DateTime<Utc>,
        focus_id: Uuid,
        focus_name: &str,
        board_id: Option<Uuid>,
    ) -> CoreResult<()> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM tasks
             WHERE focus_session_id = ?1 AND parent_id IS NULL AND status != 'removed'",
        )?;
        let task_ids: Vec<String> = stmt
            .query_map(params![focus_id.to_string()], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        if task_ids.is_empty() {
            return Ok(());
        }

        let epic_id = Uuid::now_v7();
        let short_id = self.next_short_id("tasks")?;
        let now_str = now.to_rfc3339();
        self.conn.execute(
            "INSERT INTO tasks
             (id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id, lane,
              position, hidden, recurrence, focus_session_id, created_at, updated_at)
             VALUES (?1, ?2, NULL, ?3, 1, 'none', 'pending', NULL, ?4, 'now', ?5, 0, NULL, NULL, ?6, ?6)",
            params![
                epic_id.to_string(),
                short_id,
                focus_name,
                board_id.map(|u| u.to_string()),
                short_id,
                &now_str,
            ],
        )?;
        if let Some(bid) = board_id {
            self.conn.execute(
                "INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
                 VALUES (?1, ?2, 'now', ?3)",
                params![bid.to_string(), epic_id.to_string(), short_id],
            )?;
        }
        for tid in task_ids {
            self.conn.execute(
                "UPDATE tasks SET parent_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![epic_id.to_string(), &now_str, tid],
            )?;
        }
        Ok(())
    }

    fn spawn_next_recurring_task(
        &mut self,
        now: DateTime<Utc>,
        prev: &TaskView,
        rule: &Recurrence,
        alarm_meta: Option<AlarmCarryMeta>,
    ) -> CoreResult<()> {
        let meta = alarm_meta.unwrap_or_default();
        let prev_floating = meta
            .floating_local
            .as_deref()
            .and_then(parse_floating_local);
        let prev_utc = prev.due_at.unwrap_or(now);
        let (next_utc, next_floating) =
            rule.next_after(prev_utc, prev_floating, now, self.clock.local_offset_secs());

        let prev_snap = self.snapshot_task(prev.id)?;
        let new_id = Uuid::now_v7();
        let short_id = self.next_short_id("tasks")?;
        let now_str = now.to_rfc3339();
        let next_due_str = next_utc.to_rfc3339();

        self.conn.execute(
            "INSERT INTO tasks
             (id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id, lane,
              position, hidden, recurrence, focus_session_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7, ?8, ?9, ?10, 0, ?11, NULL, ?12, ?12)",
            params![
                new_id.to_string(),
                short_id,
                prev_snap.parent_id.map(|u| u.to_string()),
                &prev_snap.text,
                prev_snap.is_epic as i32,
                prev_snap.priority.as_str(),
                &next_due_str,
                prev_snap.board_id.map(|u| u.to_string()),
                prev_snap.lane.as_str(),
                short_id,
                &prev_snap.recurrence,
                &now_str,
            ],
        )?;
        for bid in &prev_snap.board_ids {
            self.conn.execute(
                "INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![bid.to_string(), new_id.to_string(), prev_snap.lane.as_str(), short_id],
            )?;
        }

        let alarm_id = Uuid::now_v7();
        let alarm_short = self.next_short_id("alarms")?;
        self.conn.execute(
            "INSERT INTO alarms
             (id, short_id, kind, task_id, label, fires_at, floating_local, status, sound,
              recurrence, hook_cmd, hook_cwd, created_at, updated_at)
             VALUES (?1, ?2, 'reminder', ?3, ?4, ?5, ?6, 'armed', ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                alarm_id.to_string(),
                alarm_short,
                new_id.to_string(),
                &prev_snap.text,
                &next_due_str,
                next_floating.map(format_floating_local),
                meta.sound,
                &prev_snap.recurrence,
                meta.hook_cmd,
                meta.hook_cwd,
                &now_str,
            ],
        )?;
        Ok(())
    }

    fn collect_subtree_ids(&self, root: Uuid) -> CoreResult<Vec<Uuid>> {
        let mut visited = HashSet::new();
        let mut order = Vec::new();
        let mut queue = VecDeque::new();
        visited.insert(root);
        queue.push_back(root);

        while let Some(cur) = queue.pop_front() {
            order.push(cur);
            let mut stmt = self
                .conn
                .prepare("SELECT id FROM tasks WHERE parent_id = ?1")?;
            let children: Vec<String> = stmt
                .query_map(params![cur.to_string()], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            for cid_str in children {
                if let Ok(cid) = parse_uuid(&cid_str)
                    && visited.insert(cid)
                {
                    queue.push_back(cid);
                }
            }
        }
        Ok(order)
    }

    fn snapshot_task(&self, id: Uuid) -> CoreResult<TaskSnapshot> {
        let row = self.conn.query_row(
            "SELECT id, short_id, parent_id, text, is_epic, priority, status, due_at, board_id,
                    lane, position, hidden, recurrence, focus_session_id, created_at, completed_at
             FROM tasks WHERE id = ?1",
            params![id.to_string()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i32>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i32>(11)?,
                    r.get::<_, Option<String>>(12)?,
                    r.get::<_, Option<String>>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, Option<String>>(15)?,
                ))
            },
        )?;

        let mut stmt = self
            .conn
            .prepare("SELECT board_id FROM board_items WHERE task_id = ?1")?;
        let mut board_ids: Vec<Uuid> = stmt
            .query_map(params![id.to_string()], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|s| parse_uuid(&s).ok())
            .collect();
        let board_id = row.8.and_then(|s| parse_uuid(&s).ok());
        if board_ids.is_empty()
            && let Some(bid) = board_id
        {
            board_ids.push(bid);
        }

        Ok(TaskSnapshot {
            id: parse_uuid(&row.0)?,
            short_id: row.1,
            parent_id: row.2.and_then(|s| parse_uuid(&s).ok()),
            text: row.3,
            is_epic: row.4 != 0,
            priority: Priority::parse(&row.5).unwrap_or(Priority::None),
            status: parse_task_status(&row.6),
            due_at: row.7.and_then(|s| parse_dt(&s).ok()),
            board_id,
            board_ids,
            lane: Lane::parse(&row.9).unwrap_or(Lane::Now),
            position: row.10,
            hidden: row.11 != 0,
            recurrence: row.12,
            focus_session_id: row.13.and_then(|s| parse_uuid(&s).ok()),
            created_at: parse_dt(&row.14)?,
            completed_at: row.15.and_then(|s| parse_dt(&s).ok()),
        })
    }

    fn task_board_id(&self, id: Uuid) -> CoreResult<Option<Uuid>> {
        let row: Option<Option<String>> = self
            .conn
            .query_row(
                "SELECT board_id FROM tasks WHERE id = ?1",
                params![id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(row.flatten().and_then(|s| parse_uuid(&s).ok()))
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
        redo: Option<&UndoAction>,
        clears_redo_stack: bool,
    ) -> CoreResult<u64> {
        if clears_redo_stack {
            self.conn
                .execute("UPDATE events SET redo_json = NULL WHERE undone = 1", [])?;
        }
        let payload_json = serde_json::to_string(payload)?;
        let inverse_json = inverse.map(serde_json::to_string).transpose()?;
        let redo_json = redo.map(serde_json::to_string).transpose()?;
        self.conn.execute(
            "INSERT INTO events (kind, payload_json, inverse_json, redo_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind, payload_json, inverse_json, redo_json, now.to_rfc3339()],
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
                        (SELECT COUNT(DISTINCT bi.task_id)
                         FROM board_items bi
                         JOIN tasks t ON t.id = bi.task_id
                         WHERE bi.board_id = b.id AND t.status = 'pending' AND t.hidden = 0)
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
                    (SELECT COUNT(DISTINCT bi.task_id)
                     FROM board_items bi
                     JOIN tasks t ON t.id = bi.task_id
                     WHERE bi.board_id = b.id AND t.status = 'pending' AND t.hidden = 0)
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
        let mut task = self.conn.query_row(
            "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                    t.due_at, b.name, t.lane, t.position, t.hidden, t.recurrence,
                    t.created_at, t.completed_at
             FROM tasks t
             LEFT JOIN boards b ON b.id = t.board_id
             WHERE t.id = ?1",
            params![id.to_string()],
            row_to_task_view,
        )?;
        self.hydrate_tasks(std::slice::from_mut(&mut task))?;
        Ok(task)
    }

    fn list_tasks(
        &self,
        include_completed: bool,
        include_hidden: bool,
        board_name: Option<&str>,
    ) -> CoreResult<Vec<TaskView>> {
        let status_clause = if include_completed {
            "t.status IN ('pending', 'completed')"
        } else {
            "t.status = 'pending'"
        };
        let hidden_clause = if include_hidden {
            ""
        } else {
            "AND t.hidden = 0"
        };

        let mut tasks = Vec::new();
        if let Some(bname) = board_name {
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, bp.name, bi.lane, bi.position, t.hidden, t.recurrence,
                        t.created_at, t.completed_at
                 FROM tasks t
                 JOIN board_items bi ON bi.task_id = t.id
                 JOIN boards bf ON bf.id = bi.board_id
                 LEFT JOIN boards bp ON bp.id = t.board_id
                 WHERE {status_clause} {hidden_clause} AND bf.name = ?1 COLLATE NOCASE
                 ORDER BY CASE bi.lane WHEN 'now' THEN 0 ELSE 1 END, bi.position ASC, t.short_id ASC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map(params![bname], row_to_task_view)? {
                tasks.push(row?);
            }
        } else {
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, b.name, t.lane, t.position, t.hidden, t.recurrence,
                        t.created_at, t.completed_at
                 FROM tasks t
                 LEFT JOIN boards b ON b.id = t.board_id
                 WHERE {status_clause} {hidden_clause}
                 ORDER BY CASE t.lane WHEN 'now' THEN 0 ELSE 1 END, t.position ASC, t.short_id ASC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map([], row_to_task_view)? {
                tasks.push(row?);
            }
        }
        self.hydrate_tasks(&mut tasks)?;
        Ok(tasks)
    }

    fn search_tasks(
        &self,
        query: &str,
        include_archive: bool,
        overdue: bool,
        upcoming: bool,
    ) -> CoreResult<Vec<TaskView>> {
        let now_str = self.clock.now_utc().to_rfc3339();
        let fts_match = build_fts_query(query);

        let mut conds = Vec::new();
        if !include_archive {
            conds.push("t.status = 'pending'".to_string());
        }
        if overdue {
            conds.push(format!("t.due_at IS NOT NULL AND t.due_at < '{now_str}'"));
        }
        if upcoming {
            conds.push(format!("t.due_at IS NOT NULL AND t.due_at >= '{now_str}'"));
        }

        let mut tasks = Vec::new();
        if let Some(expr) = fts_match {
            conds.push("tasks_fts MATCH ?1".to_string());
            let where_sql = conds.join(" AND ");
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, b.name, t.lane, t.position, t.hidden, t.recurrence,
                        t.created_at, t.completed_at
                 FROM tasks_fts
                 JOIN tasks t ON t.id = tasks_fts.task_id
                 LEFT JOIN boards b ON b.id = t.board_id
                 WHERE {where_sql}
                 ORDER BY bm25(tasks_fts), t.updated_at DESC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map(params![expr], row_to_task_view)? {
                tasks.push(row?);
            }
        } else {
            let where_sql = if conds.is_empty() {
                "1 = 1".to_string()
            } else {
                conds.join(" AND ")
            };
            let sql = format!(
                "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                        t.due_at, b.name, t.lane, t.position, t.hidden, t.recurrence,
                        t.created_at, t.completed_at
                 FROM tasks t
                 LEFT JOIN boards b ON b.id = t.board_id
                 WHERE {where_sql}
                 ORDER BY COALESCE(t.due_at, t.updated_at) ASC"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            for row in stmt.query_map([], row_to_task_view)? {
                tasks.push(row?);
            }
        }

        self.hydrate_tasks(&mut tasks)?;
        Ok(tasks)
    }

    fn list_archive(
        &self,
        done: bool,
        removed: bool,
        since: Option<&str>,
        until: Option<&str>,
        limit: Option<u32>,
    ) -> CoreResult<Vec<TaskView>> {
        let now = self.clock.now_utc();
        let offset = self.clock.local_offset_secs();

        let status_clause = match (done, removed) {
            (true, false) => "t.status = 'completed'",
            (false, true) => "t.status = 'removed'",
            _ => "t.status IN ('completed', 'removed')",
        };

        let since_dt = match since {
            Some(s) => Some(parse_archive_bound(s, now, offset)?),
            None => None,
        };
        let until_dt = match until {
            Some(u) => Some(parse_archive_bound(u, now, offset)?),
            None => None,
        };
        let lim = limit.unwrap_or(50) as i64;

        let sql = format!(
            "SELECT t.id, t.short_id, t.parent_id, t.text, t.is_epic, t.priority, t.status,
                    t.due_at, b.name, t.lane, t.position, t.hidden, t.recurrence,
                    t.created_at, t.completed_at
             FROM tasks t
             LEFT JOIN boards b ON b.id = t.board_id
             WHERE {status_clause}
               AND (?1 IS NULL OR COALESCE(t.completed_at, t.updated_at) >= ?1)
               AND (?2 IS NULL OR COALESCE(t.completed_at, t.updated_at) <= ?2)
             ORDER BY COALESCE(t.completed_at, t.updated_at) DESC
             LIMIT ?3"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut tasks = Vec::new();
        for row in stmt.query_map(
            params![
                since_dt.map(|d| d.to_rfc3339()),
                until_dt.map(|d| d.to_rfc3339()),
                lim
            ],
            row_to_task_view,
        )? {
            tasks.push(row?);
        }
        self.hydrate_tasks(&mut tasks)?;
        Ok(tasks)
    }

    fn hydrate_tasks(&self, tasks: &mut [TaskView]) -> CoreResult<()> {
        if tasks.is_empty() {
            return Ok(());
        }

        // 1. Multi-board memberships from `board_items`.
        let mut bstmt = self.conn.prepare(
            "SELECT bi.task_id, b.name
             FROM board_items bi
             JOIN boards b ON b.id = bi.board_id
             ORDER BY b.created_at ASC",
        )?;
        let mut board_map: HashMap<Uuid, Vec<String>> = HashMap::new();
        for row in bstmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (tid_str, bname) = row?;
            if let Ok(tid) = parse_uuid(&tid_str) {
                board_map.entry(tid).or_default().push(bname);
            }
        }
        drop(bstmt);

        // 2. Descendant progress counters (`children_done` / `children_total`).
        let mut cstmt = self.conn.prepare(
            "SELECT id, parent_id, status FROM tasks WHERE status != 'removed' AND parent_id IS NOT NULL",
        )?;
        let mut children_of: HashMap<Uuid, Vec<(Uuid, bool)>> = HashMap::new();
        for row in cstmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (cid_s, pid_s, status) = row?;
            if let (Ok(cid), Ok(pid)) = (parse_uuid(&cid_s), parse_uuid(&pid_s)) {
                children_of
                    .entry(pid)
                    .or_default()
                    .push((cid, status == "completed"));
            }
        }
        drop(cstmt);

        for task in tasks.iter_mut() {
            if let Some(list) = board_map.get(&task.id) {
                task.boards = list.clone();
            } else if let Some(ref b) = task.board {
                task.boards = vec![b.clone()];
            }

            // BFS over all non-removed descendants.
            let mut done = 0u32;
            let mut total = 0u32;
            let mut queue = VecDeque::new();
            queue.push_back(task.id);
            let mut seen = HashSet::new();
            seen.insert(task.id);
            while let Some(curr) = queue.pop_front() {
                if let Some(kids) = children_of.get(&curr) {
                    for (kid, is_done) in kids {
                        if seen.insert(*kid) {
                            total += 1;
                            if *is_done {
                                done += 1;
                            }
                            queue.push_back(*kid);
                        }
                    }
                }
            }
            task.children_done = done;
            task.children_total = total;
        }
        Ok(())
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
                 JOIN board_items bi ON bi.task_id = t.id
                 JOIN boards b ON b.id = bi.board_id
                 WHERE t.status = 'pending' AND t.hidden = 0 AND bi.lane = 'now'
                   AND b.name = ?1 COLLATE NOCASE
                 ORDER BY bi.position ASC, t.short_id ASC LIMIT ?2",
            )?;
            for row in stmt.query_map(params![bname, limit as i64], row_to_task_compact)? {
                out.push(row?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT t.id, t.short_id, t.text, t.priority, t.due_at
                 FROM tasks t
                 WHERE t.status = 'pending' AND t.hidden = 0 AND t.lane = 'now'
                 ORDER BY t.position ASC, t.short_id ASC LIMIT ?1",
            )?;
            for row in stmt.query_map(params![limit as i64], row_to_task_compact)? {
                out.push(row?);
            }
        }
        Ok(out)
    }

    fn get_alarm_by_uuid(&self, id: Uuid) -> CoreResult<AlarmView> {
        let row = self.conn.query_row(
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound,
                    recurrence, hook_cmd, hook_cwd
             FROM alarms WHERE id = ?1",
            params![id.to_string()],
            row_to_alarm_view,
        )?;
        Ok(row)
    }

    fn list_alarms(&self, include_dismissed: bool) -> CoreResult<Vec<AlarmView>> {
        let sql = if include_dismissed {
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound,
                    recurrence, hook_cmd, hook_cwd
             FROM alarms ORDER BY COALESCE(fires_at, updated_at) ASC"
        } else {
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound,
                    recurrence, hook_cmd, hook_cwd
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
            "SELECT id, short_id, kind, task_id, label, fires_at, remaining_ms, status, sound,
                    recurrence, hook_cmd, hook_cwd
             FROM alarms WHERE status = ?1 ORDER BY fires_at ASC",
        )?;
        let rows = stmt
            .query_map(params![status.as_str()], row_to_alarm_view)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn list_config(&self) -> CoreResult<Vec<ConfigEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM config ORDER BY key ASC")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ConfigEntry {
                    key: r.get(0)?,
                    value: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn list_typos(&self) -> CoreResult<Vec<TypoEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT wrong, right FROM typos ORDER BY wrong ASC")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TypoEntry {
                    from: r.get(0)?,
                    to: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

fn parse_archive_bound(raw: &str, now: DateTime<Utc>, offset: i32) -> CoreResult<DateTime<Utc>> {
    let trimmed = raw.trim();
    // Support lookback durations like `7d`, `24h`, `2w` as `now - dur` for `--since 7d`.
    if let Ok(dur) = time_parse::parse_duration(trimmed) {
        return Ok(now - dur);
    }
    Ok(time_parse::parse_when_with_offset(trimmed, now, offset)?.utc)
}

fn build_fts_query(raw: &str) -> Option<String> {
    let terms: Vec<String> = raw
        .split_whitespace()
        .map(|t| {
            t.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" "))
    }
}

fn parse_task_status(s: &str) -> TaskStatus {
    match s {
        "completed" => TaskStatus::Completed,
        "removed" => TaskStatus::Removed,
        _ => TaskStatus::Pending,
    }
}

fn row_to_task_view(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskView> {
    let id_str: String = row.get(0)?;
    let parent_str: Option<String> = row.get(2)?;
    let priority_str: String = row.get(5)?;
    let status_str: String = row.get(6)?;
    let due_str: Option<String> = row.get(7)?;
    let lane_str: String = row.get(9)?;
    let created_str: String = row.get(13)?;
    let completed_str: Option<String> = row.get(14)?;

    Ok(TaskView {
        id: Uuid::parse_str(&id_str).unwrap_or_default(),
        short_id: row.get(1)?,
        parent_id: parent_str.and_then(|s| Uuid::parse_str(&s).ok()),
        text: row.get(3)?,
        is_epic: row.get::<_, i32>(4)? != 0,
        priority: Priority::parse(&priority_str).unwrap_or(Priority::None),
        status: parse_task_status(&status_str),
        due_at: due_str.and_then(|s| parse_dt(&s).ok()),
        board: row.get(8)?,
        boards: Vec::new(),
        lane: Lane::parse(&lane_str).unwrap_or(Lane::Now),
        position: row.get(10)?,
        hidden: row.get::<_, i32>(11)? != 0,
        children_done: 0,
        children_total: 0,
        recurrence: row.get(12)?,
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
    let hook_cmd: Option<String> = row.get(10)?;
    let hook_cwd: Option<String> = row.get(11)?;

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
        recurrence: row.get(9)?,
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

    fn simple_task(text: &str) -> Command {
        Command::TaskCreate {
            text: text.into(),
            parent: None,
            is_epic: false,
            priority: Priority::None,
            due: None,
            repeat: None,
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        }
    }

    #[test]
    fn task_lifecycle_undo_and_redo() {
        let (mut core, _) = setup();

        let created = core
            .execute(Command::TaskCreate {
                text: "Ship v2 slice".into(),
                parent: None,
                is_epic: false,
                priority: Priority::High,
                due: Some("30m".into()),
                repeat: None,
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

        core.execute(Command::Redo).unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 0);
    }

    #[test]
    fn subtree_cascade_epic_counters_reorder_and_hide() {
        let (mut core, _) = setup();

        // Epic #1 with subtasks #2 and #3.
        core.execute(Command::TaskCreate {
            text: "Release v2".into(),
            parent: None,
            is_epic: true,
            priority: Priority::None,
            due: None,
            repeat: None,
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        })
        .unwrap();

        for name in ["Build core", "Build cli"] {
            core.execute(Command::TaskCreate {
                text: name.into(),
                parent: Some(EntityRef::ShortId(1)),
                is_epic: false,
                priority: Priority::None,
                due: None,
                repeat: None,
                board: None,
                lane: Lane::Now,
                off_board: false,
                sound: None,
                on_fire: None,
            })
            .unwrap();
        }

        // Complete one subtask -> epic progress [1/2].
        core.execute(Command::TaskComplete {
            id: EntityRef::ShortId(2),
        })
        .unwrap();
        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskList {
                include_completed: true,
                include_hidden: false,
                board: None,
                all_boards: true,
            })
            .unwrap()
        else {
            unreachable!();
        };
        let epic = tasks.iter().find(|t| t.short_id == 1).unwrap();
        assert_eq!((epic.children_done, epic.children_total), (1, 2));

        // Completing parent cascades to #3; Undo restores both #1 and #3 cleanly.
        core.execute(Command::TaskComplete {
            id: EntityRef::ShortId(1),
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 0);

        core.execute(Command::Undo).unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 2); // #1 and #3

        // Hide #3 -> excluded from default TaskList & pending_count, visible with include_hidden.
        core.execute(Command::TaskSetHidden {
            id: EntityRef::ShortId(3),
            hidden: true,
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 1);

        // Add sibling #4 and reorder it to Top.
        core.execute(simple_task("Top root")).unwrap();
        core.execute(Command::TaskReorder {
            id: EntityRef::ShortId(4),
            placement: ReorderPlacement::Top,
        })
        .unwrap();
        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskList {
                include_completed: false,
                include_hidden: false,
                board: None,
                all_boards: true,
            })
            .unwrap()
        else {
            unreachable!();
        };
        assert_eq!(tasks[0].short_id, 4);
    }

    #[test]
    fn multi_board_membership_and_focus_auto_epic() {
        let (mut core, clock) = setup();

        core.execute(Command::BoardCreate {
            name: "work".into(),
            activate: true,
        })
        .unwrap();
        core.execute(Command::BoardCreate {
            name: "home".into(),
            activate: false,
        })
        .unwrap();

        core.execute(Command::FocusStart {
            duration: "25m".into(),
            name: Some("Sprint 1".into()),
            group_epic: true,
        })
        .unwrap();

        core.execute(simple_task("Fix IPC")).unwrap();
        core.execute(Command::TaskMove {
            id: EntityRef::ShortId(1),
            parent: None,
            clear_parent: false,
            board: None,
            add_board: Some("home".into()),
            remove_board: None,
            lane: None,
        })
        .unwrap();

        // Task #1 should appear on BOTH `work` and `home`.
        for b in ["work", "home"] {
            let QueryResult::TaskList { tasks, .. } = core
                .query(Query::TaskList {
                    include_completed: false,
                    include_hidden: false,
                    board: Some(b.into()),
                    all_boards: false,
                })
                .unwrap()
            else {
                unreachable!();
            };
            assert_eq!(tasks.len(), 1);
            assert_eq!(tasks[0].boards, vec!["work", "home"]);
        }

        // Expire focus session -> auto-creates epic "Sprint 1" parenting #1.
        clock.advance(Duration::minutes(30));
        let due = core.process_due().unwrap();
        assert_eq!(due.ended_focus.len(), 1);

        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskList {
                include_completed: false,
                include_hidden: false,
                board: None,
                all_boards: true,
            })
            .unwrap()
        else {
            unreachable!();
        };
        let epic = tasks.iter().find(|t| t.is_epic).unwrap();
        assert_eq!(epic.text, "Sprint 1");
        let child = tasks.iter().find(|t| t.short_id == 1).unwrap();
        assert_eq!(child.parent_id, Some(epic.id));
    }

    #[test]
    fn recurring_task_and_alarm_plus_fts5_archive_config_typos() {
        let (mut core, clock) = setup();

        // Recurring daily task due at 09:30.
        core.execute(Command::TaskCreate {
            text: "Standup sync".into(),
            parent: None,
            is_epic: false,
            priority: Priority::Medium,
            due: Some("09:30".into()),
            repeat: Some("daily".into()),
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        })
        .unwrap();

        // Completing it archives #1 and spawns #2 for tomorrow 09:30.
        core.execute(Command::TaskComplete {
            id: EntityRef::ShortId(1),
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 1);

        // Recurring alarm re-arms on Dismiss instead of being dismissed.
        core.execute(Command::AlarmCreate {
            at: "10:00".into(),
            label: Some("Take break".into()),
            repeat: Some("daily".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();
        clock.advance(Duration::hours(1)); // 10:00Z
        let due = core.process_due().unwrap();
        assert!(due.triggered_alarms.iter().any(|a| a.label == "Take break"));
        let break_alarm = due
            .triggered_alarms
            .iter()
            .find(|a| a.label == "Take break")
            .unwrap();
        core.execute(Command::AlarmAction {
            id: EntityRef::Uuid(break_alarm.id),
            action: AlarmActionKind::Dismiss,
        })
        .unwrap();
        let QueryResult::AlarmsList { alarms } = core
            .query(Query::AlarmsList {
                include_dismissed: false,
            })
            .unwrap()
        else {
            unreachable!();
        };
        let rearmed = alarms.iter().find(|a| a.id == break_alarm.id).unwrap();
        assert_eq!(rearmed.status, AlarmStatus::Armed);
        assert!(rearmed.fires_at.unwrap() > clock.now_utc());

        // FTS5 search finds pending and archived tasks.
        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskSearch {
                query: "standup".into(),
                include_archive: true,
                overdue: false,
                upcoming: false,
            })
            .unwrap()
        else {
            unreachable!();
        };
        assert_eq!(tasks.len(), 2);

        // Archive lists completed #1 and supports restore.
        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::ArchiveList {
                done: true,
                removed: false,
                since: Some("1d".into()),
                until: None,
                limit: Some(10),
            })
            .unwrap()
        else {
            unreachable!();
        };
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].short_id, 1);

        core.execute(Command::TaskRestore {
            id: EntityRef::ShortId(1),
        })
        .unwrap();
        assert_eq!(core.status_summary().unwrap().pending_count, 2);

        // Config & Typos persistence.
        core.execute(Command::ConfigSet {
            key: "panel.layout".into(),
            value: Some("side".into()),
        })
        .unwrap();
        let QueryResult::ConfigList { entries } = core.query(Query::ConfigList).unwrap() else {
            unreachable!();
        };
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "side");

        core.execute(Command::TypoSet {
            from: "ad".into(),
            to: "add".into(),
        })
        .unwrap();
        let QueryResult::TypoList { entries } = core.query(Query::TypoList).unwrap() else {
            unreachable!();
        };
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].to, "add");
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
            repeat: None,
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
            group_epic: false,
        })
        .unwrap();

        clock.advance(Duration::hours(2));

        let due = core.process_due().unwrap();
        assert_eq!(due.triggered_alarms.len(), 2);
        assert_eq!(due.triggered_alarms[0].label, "Standup");
        assert_eq!(due.triggered_alarms[1].label, "tea");
        assert_eq!(due.ended_focus.len(), 1);
        assert_eq!(due.ended_focus[0].name, "Deep work");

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
        let t0 = DateTime::parse_from_rfc3339("2026-03-29T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let clock = Arc::new(FixedClock::with_offset(t0, 3600));
        let mut core = Core::open_in_memory(clock.clone()).unwrap();

        core.execute(Command::AlarmCreate {
            at: "08:00".into(),
            label: Some("Wake up".into()),
            repeat: None,
            sound: None,
            on_fire: None,
        })
        .unwrap();

        core.execute(Command::TaskCreate {
            text: "Morning pill".into(),
            parent: None,
            is_epic: false,
            priority: Priority::None,
            due: Some("08:00".into()),
            repeat: None,
            board: None,
            lane: Lane::Now,
            off_board: false,
            sound: None,
            on_fire: None,
        })
        .unwrap();

        core.execute(Command::TimerStart {
            duration: "7h".into(),
            label: Some("7h timer".into()),
            sound: None,
            on_fire: None,
        })
        .unwrap();

        clock.advance(Duration::hours(2));
        clock.set_offset_secs(7200);

        let due_at_02z = core.process_due().unwrap();
        assert!(due_at_02z.triggered_alarms.is_empty());
        assert_eq!(due_at_02z.events.len(), 1);

        clock.advance(Duration::hours(4));
        let due_at_06z = core.process_due().unwrap();
        let labels: Vec<&str> = due_at_06z
            .triggered_alarms
            .iter()
            .map(|a| a.label.as_str())
            .collect();
        assert_eq!(labels.len(), 2);
        assert!(labels.contains(&"Wake up"));
        assert!(labels.contains(&"Morning pill"));

        let QueryResult::TaskList { tasks, .. } = core
            .query(Query::TaskList {
                include_completed: false,
                include_hidden: false,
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

        clock.advance(Duration::hours(1));
        let due_at_07z = core.process_due().unwrap();
        assert_eq!(due_at_07z.triggered_alarms.len(), 1);
        assert_eq!(due_at_07z.triggered_alarms[0].label, "7h timer");
    }
}
}

#[cfg(feature = "sqlite")]
pub use sqlite_engine::*;
