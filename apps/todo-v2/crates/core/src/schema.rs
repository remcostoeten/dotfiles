use crate::error::CoreResult;
use rusqlite::Connection;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS boards (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    is_active   INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tasks (
    id           TEXT PRIMARY KEY,
    short_id     INTEGER NOT NULL UNIQUE,
    parent_id    TEXT NULL REFERENCES tasks(id) ON DELETE SET NULL,
    text         TEXT NOT NULL,
    is_epic      INTEGER NOT NULL DEFAULT 0,
    priority     TEXT NOT NULL DEFAULT 'none',
    status       TEXT NOT NULL DEFAULT 'pending',
    due_at       TEXT NULL,
    board_id     TEXT NULL REFERENCES boards(id) ON DELETE SET NULL,
    lane         TEXT NOT NULL DEFAULT 'now',
    position     INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    completed_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status);
CREATE INDEX IF NOT EXISTS idx_tasks_board  ON tasks(board_id, lane, position);
CREATE INDEX IF NOT EXISTS idx_tasks_due    ON tasks(due_at);

CREATE TABLE IF NOT EXISTS focus_sessions (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    board_id    TEXT NULL REFERENCES boards(id) ON DELETE SET NULL,
    started_at  TEXT NOT NULL,
    ends_at     TEXT NOT NULL,
    status      TEXT NOT NULL DEFAULT 'active'
);

CREATE INDEX IF NOT EXISTS idx_focus_status ON focus_sessions(status, ends_at);

CREATE TABLE IF NOT EXISTS alarms (
    id           TEXT PRIMARY KEY,
    short_id     INTEGER NOT NULL UNIQUE,
    kind         TEXT NOT NULL,
    task_id      TEXT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    label        TEXT NOT NULL,
    fires_at     TEXT NULL,
    remaining_ms INTEGER NULL,
    status       TEXT NOT NULL DEFAULT 'armed',
    sound        TEXT NULL,
    hook_cmd     TEXT NULL,
    hook_cwd     TEXT NULL,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_alarms_status_fire ON alarms(status, fires_at);

CREATE TABLE IF NOT EXISTS events (
    seq          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind         TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    inverse_json TEXT NULL,
    undone       INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL
);
"#;

pub fn configure_and_migrate(conn: &Connection) -> CoreResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current < 1 {
        conn.execute_batch(MIGRATION_V1)?;
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (1, datetime('now'))",
            [],
        )?;
    }

    if current < 2 {
        conn.execute_batch("ALTER TABLE alarms ADD COLUMN floating_local TEXT NULL;")?;
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (2, datetime('now'))",
            [],
        )?;
    }

    if current < 3 {
        conn.execute_batch(MIGRATION_V3)?;
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (3, datetime('now'))",
            [],
        )?;
    }

    Ok(())
}

const MIGRATION_V3: &str = r#"
ALTER TABLE tasks ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN recurrence TEXT NULL;
ALTER TABLE tasks ADD COLUMN focus_session_id TEXT NULL;
ALTER TABLE alarms ADD COLUMN recurrence TEXT NULL;
ALTER TABLE focus_sessions ADD COLUMN group_epic INTEGER NOT NULL DEFAULT 0;
ALTER TABLE events ADD COLUMN redo_json TEXT NULL;

CREATE TABLE IF NOT EXISTS board_items (
    board_id TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    task_id  TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    lane     TEXT NOT NULL DEFAULT 'now',
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (board_id, task_id)
);

CREATE INDEX IF NOT EXISTS idx_board_items_board ON board_items(board_id, lane, position);
CREATE INDEX IF NOT EXISTS idx_board_items_task  ON board_items(task_id);

INSERT OR IGNORE INTO board_items (board_id, task_id, lane, position)
SELECT board_id, id, lane, position FROM tasks WHERE board_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS config (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS typos (
    wrong      TEXT PRIMARY KEY COLLATE NOCASE,
    right      TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS tasks_fts USING fts5(
    text,
    task_id UNINDEXED
);

INSERT INTO tasks_fts(task_id, text) SELECT id, text FROM tasks;

CREATE TRIGGER IF NOT EXISTS tasks_fts_ai AFTER INSERT ON tasks BEGIN
    INSERT INTO tasks_fts(task_id, text) VALUES (new.id, new.text);
END;

CREATE TRIGGER IF NOT EXISTS tasks_fts_ad AFTER DELETE ON tasks BEGIN
    DELETE FROM tasks_fts WHERE task_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS tasks_fts_au AFTER UPDATE OF text ON tasks BEGIN
    DELETE FROM tasks_fts WHERE task_id = old.id;
    INSERT INTO tasks_fts(task_id, text) VALUES (new.id, new.text);
END;
"#;
