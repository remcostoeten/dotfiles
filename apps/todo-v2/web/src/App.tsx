import { useCallback, useEffect, useMemo, useState, type DragEvent, type FormEvent } from "react"
import {
  Archive,
  Bell,
  BellOff,
  Flame,
  FolderKanban,
  LayoutGrid,
  Plus,
  Redo2,
  Search,
  Settings,
  Timer,
  Undo2,
  X,
} from "lucide-react"
import {
  createControllerFromConnection,
  discoverInitialConnection,
  saveConnection,
  TodoContext,
  useTodoContext,
  useTodoSnapshot,
  type SavedConnection,
} from "./effect/bootstrap"
import type { TodoController } from "./effect/store"
import { ArchiveView } from "./components/ArchiveView"
import { BoardView } from "./components/BoardView"
import { CommandPalette } from "./components/CommandPalette"
import { SettingsView } from "./components/SettingsView"
import { TaskDrawer } from "./components/TaskDrawer"
import { TimersView } from "./components/TimersView"
import { formatCountdown, useLiveNow } from "./utils/time"

const THEME_KEY = "todo-v2.theme.v1"

const loadTheme = (): "obsidian" | "paper" => {
  try {
    return window.localStorage.getItem(THEME_KEY) === "paper" ? "paper" : "obsidian"
  } catch {
    return "obsidian"
  }
}

export function App() {
  const [connection, setConnection] = useState<SavedConnection>({
    mode: "mock",
    baseUrl: "http://127.0.0.1:4193",
    token: "",
  })
  const [controller, setController] = useState<TodoController>(() =>
    createControllerFromConnection({ mode: "mock", baseUrl: "http://127.0.0.1:4193", token: "" })
  )
  const [theme, setThemeState] = useState<"obsidian" | "paper">(loadTheme)

  const setTheme = useCallback((next: "obsidian" | "paper") => {
    setThemeState(next)
    document.documentElement.dataset.theme = next
    try {
      window.localStorage.setItem(THEME_KEY, next)
    } catch {
      // ignore
    }
  }, [])

  useEffect(() => {
    document.documentElement.dataset.theme = theme
  }, [theme])

  const applyConnection = useCallback((next: SavedConnection) => {
    saveConnection(next)
    setConnection(next)
    setController((prev) => {
      void prev.dispose()
      return createControllerFromConnection(next)
    })
  }, [])

  // Auto-discover Tauri daemon or saved connection on initial boot.
  useEffect(() => {
    let active = true
    void discoverInitialConnection().then((discovered) => {
      if (!active) return
      if (
        discovered.mode !== "mock" ||
        discovered.baseUrl !== "http://127.0.0.1:4193" ||
        discovered.token !== ""
      ) {
        applyConnection(discovered)
      }
    })
    return () => {
      active = false
    }
  }, [applyConnection])

  // Cleanly dispose Effect ManagedRuntime on unmount.
  useEffect(() => {
    return () => {
      void controller.dispose()
    }
  }, [controller])

  const ctxValue = useMemo(
    () => ({ controller, connection, applyConnection, theme, setTheme }),
    [controller, connection, applyConnection, theme, setTheme]
  )

  return (
    <TodoContext.Provider value={ctxValue}>
      <WorkspaceShell />
    </TodoContext.Provider>
  )
}

function WorkspaceShell() {
  const { controller } = useTodoContext()
  const snap = useTodoSnapshot()

  const [paletteOpen, setPaletteOpen] = useState(false)
  const [selectedTaskId, setSelectedTaskId] = useState<string | null>(null)
  const [draggingTaskId, setDraggingTaskId] = useState<string | null>(null)
  const [boardDragOver, setBoardDragOver] = useState<string | null>(null)
  const [newBoardName, setNewBoardName] = useState("")
  const [addingBoard, setAddingBoard] = useState(false)

  const needsLiveTick = Boolean(
    snap.summary?.active_focus ||
      snap.alarms.some((a) => a.status === "armed" && a.fires_at !== null)
  )
  const nowMs = useLiveNow(needsLiveTick)

  // Global keyboard shortcuts: Ctrl+K / Cmd+K palette, Ctrl+Z undo, Ctrl+Shift+Z redo.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey
      if (mod && e.key.toLowerCase() === "k") {
        e.preventDefault()
        setPaletteOpen((v) => !v)
        return
      }
      const tag = (e.target as HTMLElement | null)?.tagName
      const inInput = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT"
      if (inInput) return

      if (mod && e.key.toLowerCase() === "z" && !e.shiftKey) {
        e.preventDefault()
        void controller.dispatch({ op: "undo" }, "Undone")
      } else if (mod && e.key.toLowerCase() === "z" && e.shiftKey) {
        e.preventDefault()
        void controller.dispatch({ op: "redo" }, "Redone")
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [controller])

  // Auto-clear info toasts after 3.2s; keep error/alarm toasts visible longer.
  useEffect(() => {
    if (!snap.toast) return
    const ms = snap.toast.tone === "info" ? 3200 : 6500
    const id = window.setTimeout(() => void controller.clearToast(), ms)
    return () => window.clearTimeout(id)
  }, [controller, snap.toast])

  const selectedTask = useMemo(
    () =>
      selectedTaskId
        ? snap.tasks.find((t) => t.id === selectedTaskId) ??
          snap.archive.find((t) => t.id === selectedTaskId) ??
          null
        : null,
    [selectedTaskId, snap.archive, snap.tasks]
  )

  const handleCreateBoard = async (e: FormEvent) => {
    e.preventDefault()
    const name = newBoardName.trim()
    if (!name) return
    const res = await controller.dispatch(
      { op: "board_create", args: { name, activate: true } },
      `Board "${name}" created`
    )
    if (res) {
      setNewBoardName("")
      setAddingBoard(false)
      void controller.setFilters({ allBoards: false })
      void controller.setView("board")
    }
  }

  const handleBoardDrop = async (e: DragEvent<HTMLButtonElement>, boardName: string) => {
    e.preventDefault()
    const sourceId = draggingTaskId ?? e.dataTransfer.getData("text/todo-task-id")
    setBoardDragOver(null)
    setDraggingTaskId(null)
    if (!sourceId) return
    await controller.dispatch(
      {
        op: "task_move",
        args: { id: sourceId, board: boardName, clear_parent: false },
      },
      `Moved task to "${boardName}"`
    )
  }

  const ringing = snap.summary?.ringing_alarms ?? []
  const activeFocus = snap.summary?.active_focus ?? null
  const connDotClass =
    snap.connection === "live"
      ? "live"
      : snap.connection === "unauthorized" || snap.connection === "offline"
      ? "danger"
      : "warn"

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand-row">
          <div className="brand-title">
            <span className="brand-mark">t2</span>
            <span>todo v2</span>
          </div>
          <button
            type="button"
            className="status-pill"
            onClick={() => void controller.setView("settings")}
            title={snap.lastError ?? "Connection status"}
          >
            <span className={`status-dot ${connDotClass}`} />
            {snap.mode === "mock" ? "demo" : snap.connection}
          </button>
        </div>

        <button
          type="button"
          className="search-trigger"
          onClick={() => setPaletteOpen(true)}
        >
          <span className="row">
            <Search size={14} />
            <span>Search / Command…</span>
          </span>
          <span className="kbd">⌘K</span>
        </button>

        {activeFocus && (
          <div className="focus-banner">
            <div className="focus-banner-top">
              <span className="row">
                <Flame size={13} /> {activeFocus.name}
              </span>
              <button
                type="button"
                className="btn btn-sm"
                style={{ padding: "2px 6px", fontSize: 11 }}
                onClick={() => void controller.dispatch({ op: "focus_stop" }, "Focus stopped")}
              >
                Stop
              </button>
            </div>
            <div className="focus-banner-time">
              {formatCountdown(activeFocus.ends_at, nowMs)}
            </div>
          </div>
        )}

        <nav className="nav-section" aria-label="Views">
          <button
            type="button"
            className={`nav-item ${snap.activeView === "board" ? "active" : ""}`}
            onClick={() => void controller.setView("board")}
          >
            <span className="nav-item-left">
              <LayoutGrid size={15} />
              <span className="nav-item-label">Board</span>
            </span>
            <span className="badge">{snap.summary?.pending_count ?? 0}</span>
          </button>

          <button
            type="button"
            className={`nav-item ${snap.activeView === "timers" ? "active" : ""}`}
            onClick={() => void controller.setView("timers")}
          >
            <span className="nav-item-left">
              <Timer size={15} />
              <span className="nav-item-label">Timers & Focus</span>
            </span>
            {ringing.length > 0 ? (
              <span className="badge danger">{ringing.length}</span>
            ) : (
              <span className="badge">{snap.alarms.length}</span>
            )}
          </button>

          <button
            type="button"
            className={`nav-item ${snap.activeView === "archive" ? "active" : ""}`}
            onClick={() => void controller.setView("archive")}
          >
            <span className="nav-item-left">
              <Archive size={15} />
              <span className="nav-item-label">Archive</span>
            </span>
          </button>

          <button
            type="button"
            className={`nav-item ${snap.activeView === "settings" ? "active" : ""}`}
            onClick={() => void controller.setView("settings")}
          >
            <span className="nav-item-left">
              <Settings size={15} />
              <span className="nav-item-label">Settings</span>
            </span>
          </button>
        </nav>

        <div className="nav-section">
          <div className="nav-heading">
            <span>Boards</span>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              style={{ padding: "2px 4px" }}
              aria-label="New board"
              onClick={() => setAddingBoard((v) => !v)}
            >
              <Plus size={13} />
            </button>
          </div>

          {addingBoard && (
            <form onSubmit={(e) => void handleCreateBoard(e)} className="row" style={{ padding: "2px 4px 6px" }}>
              <input
                className="input"
                style={{ flex: 1, padding: "5px 8px", fontSize: 12.5, minWidth: 0 }}
                placeholder="Board name…"
                autoFocus
                value={newBoardName}
                onChange={(e) => setNewBoardName(e.target.value)}
              />
              <button type="submit" className="btn btn-primary btn-sm">
                Add
              </button>
            </form>
          )}

          <button
            type="button"
            className={`nav-item ${
              snap.activeView === "board" && snap.allBoards ? "active" : ""
            }`}
            onClick={() => {
              void controller.setFilters({ allBoards: true })
              void controller.setView("board")
            }}
          >
            <span className="nav-item-left">
              <FolderKanban size={14} />
              <span className="nav-item-label">All boards</span>
            </span>
          </button>

          {snap.boards.map((board) => {
            const isSelected =
              snap.activeView === "board" && !snap.allBoards && board.is_active
            return (
              <button
                key={board.id}
                type="button"
                className={`nav-item ${isSelected ? "active" : ""} ${
                  boardDragOver === board.name ? "drag-over" : ""
                }`}
                onClick={() => {
                  void controller.dispatch({ op: "board_use", args: { name: board.name } })
                  void controller.setFilters({ allBoards: false })
                  void controller.setView("board")
                }}
                onDragOver={(e) => {
                  if (!draggingTaskId) return
                  e.preventDefault()
                  setBoardDragOver(board.name)
                }}
                onDragLeave={() => {
                  if (boardDragOver === board.name) setBoardDragOver(null)
                }}
                onDrop={(e) => void handleBoardDrop(e, board.name)}
              >
                <span className="nav-item-left">
                  <FolderKanban size={14} />
                  <span className="nav-item-label">{board.name}</span>
                </span>
                <span className="badge">{board.pending_count}</span>
              </button>
            )
          })}
        </div>

        <div className="sidebar-footer">
          <button
            type="button"
            className="btn btn-sm"
            style={{ flex: 1 }}
            onClick={() => void controller.dispatch({ op: "undo" }, "Undone")}
            title="Undo (Ctrl+Z)"
          >
            <Undo2 size={13} /> Undo
          </button>
          <button
            type="button"
            className="btn btn-sm"
            style={{ flex: 1 }}
            onClick={() => void controller.dispatch({ op: "redo" }, "Redone")}
            title="Redo (Ctrl+Shift+Z)"
          >
            <Redo2 size={13} /> Redo
          </button>
        </div>
      </aside>

      <main className="main-pane">
        {ringing.map((alarm) => (
          <div key={alarm.id} className="ringing-strip" role="alert">
            <div className="ringing-strip-title">
              <Bell size={16} />
              <span>Ringing: {alarm.label}</span>
            </div>
            <div className="ringing-strip-actions">
              <button
                type="button"
                className="btn btn-sm"
                onClick={() =>
                  void controller.dispatch({
                    op: "alarm_action",
                    args: { id: alarm.id, action: { kind: "snooze", duration: "5m" } },
                  })
                }
              >
                Snooze +5m
              </button>
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={() =>
                  void controller.dispatch({
                    op: "alarm_action",
                    args: { id: alarm.id, action: { kind: "dismiss" } },
                  })
                }
              >
                <BellOff size={13} /> Dismiss
              </button>
            </div>
          </div>
        ))}

        <div className="view-scroll">
          {snap.activeView === "board" && (
            <BoardView
              nowMs={nowMs}
              selectedTaskId={selectedTaskId}
              onSelectTask={(id) => setSelectedTaskId(id)}
              draggingTaskId={draggingTaskId}
              onDragTaskChange={setDraggingTaskId}
            />
          )}
          {snap.activeView === "timers" && <TimersView nowMs={nowMs} />}
          {snap.activeView === "archive" && <ArchiveView />}
          {snap.activeView === "settings" && <SettingsView />}
        </div>
      </main>

      <TaskDrawer
        task={selectedTask}
        onClose={() => setSelectedTaskId(null)}
        onSelectTask={(id) => setSelectedTaskId(id)}
      />

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onSelectTask={(id) => setSelectedTaskId(id)}
      />

      {snap.toast && (
        <div className={`toast ${snap.toast.tone}`} role="status">
          <span style={{ flex: 1 }}>{snap.toast.message}</span>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            style={{ padding: 2 }}
            aria-label="Dismiss notification"
            onClick={() => void controller.clearToast()}
          >
            <X size={14} />
          </button>
        </div>
      )}
    </div>
  )
}
