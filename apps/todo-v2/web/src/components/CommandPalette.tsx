import { useEffect, useMemo, useRef, useState } from "react"
import {
  Archive,
  Flame,
  FolderKanban,
  Moon,
  Redo2,
  Search,
  Settings,
  Sun,
  Timer,
  Undo2,
} from "lucide-react"
import type { TaskView } from "../generated"
import { useTodoContext, useTodoSnapshot } from "../effect/bootstrap"

interface CommandPaletteProps {
  readonly open: boolean
  readonly onClose: () => void
  readonly onSelectTask: (taskId: string) => void
}

interface PaletteEntry {
  readonly id: string
  readonly label: string
  readonly hint: string
  readonly kind: "task" | "action"
  readonly run: () => void
}

export function CommandPalette({ open, onClose, onSelectTask }: CommandPaletteProps) {
  const { controller, theme, setTheme } = useTodoContext()
  const snap = useTodoSnapshot()

  const [query, setQuery] = useState("")
  const [results, setResults] = useState<ReadonlyArray<TaskView>>([])
  const [activeIndex, setActiveIndex] = useState(0)
  const inputRef = useRef<HTMLInputElement | null>(null)

  useEffect(() => {
    if (!open) return
    setQuery("")
    setActiveIndex(0)
    setResults(snap.tasks.slice(0, 8))
    requestAnimationFrame(() => inputRef.current?.focus())
  }, [open])

  // Live FTS5 search via todod with cancellation flag to prevent stale race writes.
  useEffect(() => {
    if (!open) return
    let cancelled = false
    const trimmed = query.trim()
    if (!trimmed) {
      setResults(snap.tasks.slice(0, 8))
      setActiveIndex(0)
      return
    }
    const timer = window.setTimeout(() => {
      void controller.search(trimmed, { includeArchive: true }).then((hits) => {
        if (!cancelled) {
          setResults(hits.slice(0, 12))
          setActiveIndex(0)
        }
      })
    }, 90)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [controller, open, query, snap.tasks])

  const entries = useMemo<ReadonlyArray<PaletteEntry>>(() => {
    const q = query.trim().toLowerCase()
    const actions: Array<PaletteEntry> = [
      {
        id: "act-focus-25",
        label: "Start 25m Pomodoro Focus",
        hint: "focus",
        kind: "action",
        run: () => {
          void controller.dispatch(
            { op: "focus_start", args: { duration: "25m", name: "Pomodoro", group_epic: false } },
            "Focus started (25m)"
          )
        },
      },
      {
        id: "act-timer-15",
        label: "Start 15m Timer",
        hint: "timer",
        kind: "action",
        run: () => {
          void controller.dispatch(
            { op: "timer_start", args: { duration: "15m" } },
            "15m timer started"
          )
        },
      },
      {
        id: "act-undo",
        label: "Undo last action",
        hint: "Ctrl+Z",
        kind: "action",
        run: () => void controller.dispatch({ op: "undo" }, "Undone"),
      },
      {
        id: "act-redo",
        label: "Redo",
        hint: "Ctrl+Shift+Z",
        kind: "action",
        run: () => void controller.dispatch({ op: "redo" }, "Redone"),
      },
      {
        id: "act-view-board",
        label: "Go to Board",
        hint: "view",
        kind: "action",
        run: () => void controller.setView("board"),
      },
      {
        id: "act-view-timers",
        label: "Go to Timers & Focus",
        hint: "view",
        kind: "action",
        run: () => void controller.setView("timers"),
      },
      {
        id: "act-view-archive",
        label: "Go to Archive",
        hint: "view",
        kind: "action",
        run: () => void controller.setView("archive"),
      },
      {
        id: "act-view-settings",
        label: "Go to Settings",
        hint: "view",
        kind: "action",
        run: () => void controller.setView("settings"),
      },
      {
        id: "act-theme",
        label: `Switch theme to ${theme === "obsidian" ? "Paper Light" : "Obsidian Dark"}`,
        hint: "theme",
        kind: "action",
        run: () => setTheme(theme === "obsidian" ? "paper" : "obsidian"),
      },
      ...snap.boards.map((b) => ({
        id: `board-${b.id}`,
        label: `Switch to board: ${b.name}`,
        hint: `${b.pending_count} open`,
        kind: "action" as const,
        run: () => {
          void controller.dispatch({ op: "board_use", args: { name: b.name } })
          void controller.setFilters({ allBoards: false })
          void controller.setView("board")
        },
      })),
    ]

    const filteredActions = q
      ? actions.filter(
          (a) => a.label.toLowerCase().includes(q) || a.hint.toLowerCase().includes(q)
        )
      : actions.slice(0, 6)

    const taskEntries: Array<PaletteEntry> = results.map((t) => ({
      id: `task-${t.id}`,
      label: `#${t.short_id} ${t.text}`,
      hint: t.status === "pending" ? (t.board ?? t.lane) : t.status,
      kind: "task",
      run: () => {
        void controller.setView("board")
        onSelectTask(t.id)
      },
    }))

    return [...taskEntries, ...filteredActions]
  }, [controller, onSelectTask, query, results, setTheme, snap.boards, theme])

  if (!open) return null

  const executeEntry = (entry: PaletteEntry | undefined) => {
    if (!entry) return
    entry.run()
    onClose()
  }

  return (
    <div
      className="palette-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div
        className="palette-box"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault()
            onClose()
          } else if (e.key === "ArrowDown") {
            e.preventDefault()
            setActiveIndex((i) => (entries.length ? (i + 1) % entries.length : 0))
          } else if (e.key === "ArrowUp") {
            e.preventDefault()
            setActiveIndex((i) =>
              entries.length ? (i - 1 + entries.length) % entries.length : 0
            )
          } else if (e.key === "Enter") {
            e.preventDefault()
            executeEntry(entries[activeIndex])
          }
        }}
      >
        <div className="palette-input-row">
          <Search size={16} color="var(--text-muted)" />
          <input
            ref={inputRef}
            className="palette-input"
            placeholder="Search tasks (FTS5) or run a command…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <span className="kbd">ESC</span>
        </div>

        <div className="palette-list">
          {entries.length === 0 ? (
            <div className="empty-state" style={{ border: 0 }}>
              No matching tasks or commands
            </div>
          ) : (
            entries.map((entry, idx) => (
              <button
                key={entry.id}
                type="button"
                className={`palette-item ${idx === activeIndex ? "active" : ""}`}
                onMouseEnter={() => setActiveIndex(idx)}
                onClick={() => executeEntry(entry)}
              >
                <span className="row" style={{ minWidth: 0 }}>
                  {entry.id.startsWith("act-focus") ? (
                    <Flame size={14} color="var(--warn)" />
                  ) : entry.id.startsWith("act-timer") ? (
                    <Timer size={14} />
                  ) : entry.id === "act-undo" ? (
                    <Undo2 size={14} />
                  ) : entry.id === "act-redo" ? (
                    <Redo2 size={14} />
                  ) : entry.id === "act-view-archive" ? (
                    <Archive size={14} />
                  ) : entry.id === "act-view-settings" ? (
                    <Settings size={14} />
                  ) : entry.id === "act-theme" ? (
                    theme === "obsidian" ? (
                      <Sun size={14} />
                    ) : (
                      <Moon size={14} />
                    )
                  ) : (
                    <FolderKanban size={14} color="var(--text-muted)" />
                  )}
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {entry.label}
                  </span>
                </span>
                <span className="badge">{entry.hint}</span>
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  )
}
