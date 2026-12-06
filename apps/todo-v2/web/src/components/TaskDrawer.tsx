import { useEffect, useState, type FormEvent } from "react"
import {
  Check,
  Clock,
  Eye,
  EyeOff,
  Layers,
  Plus,
  RotateCcw,
  Trash2,
  X,
} from "lucide-react"
import type { TaskView } from "../generated"
import { useTodoContext, useTodoSnapshot } from "../effect/bootstrap"

interface TaskDrawerProps {
  readonly task: TaskView | null
  readonly onClose: () => void
  readonly onSelectTask: (id: string) => void
}

export function TaskDrawer({ task, onClose, onSelectTask }: TaskDrawerProps) {
  const { controller } = useTodoContext()
  const snap = useTodoSnapshot()

  const [title, setTitle] = useState("")
  const [snoozeInput, setSnoozeInput] = useState("")
  const [subtaskText, setSubtaskText] = useState("")
  const [subtaskDue, setSubtaskDue] = useState("")
  const [subtaskHook, setSubtaskHook] = useState("")

  useEffect(() => {
    if (task) {
      setTitle(task.text)
      setSnoozeInput("")
      setSubtaskText("")
      setSubtaskDue("")
      setSubtaskHook("")
    }
  }, [task?.id, task?.text])

  if (!task) return null

  const subtasks = snap.tasks.filter((t) => t.parent_id === task.id)
  const parentTask = task.parent_id
    ? snap.tasks.find((t) => t.id === task.parent_id)
    : undefined

  const saveTitle = async (e: FormEvent) => {
    e.preventDefault()
    const next = title.trim()
    if (!next || next === task.text) return
    await controller.dispatch(
      { op: "task_edit", args: { id: task.id, text: next } },
      `Updated #${task.short_id}`
    )
  }

  const applySnooze = async (e: FormEvent) => {
    e.preventDefault()
    if (!snoozeInput.trim()) return
    const res = await controller.dispatch(
      { op: "task_snooze", args: { id: task.id, until: snoozeInput.trim() } },
      `Rescheduled #${task.short_id}`
    )
    if (res) setSnoozeInput("")
  }

  const createSubtask = async (e: FormEvent) => {
    e.preventDefault()
    const trimmed = subtaskText.trim()
    if (!trimmed) return
    const res = await controller.dispatch(
      {
        op: "task_create",
        args: {
          text: trimmed,
          parent: task.id,
          is_epic: false,
          priority: "none",
          due: subtaskDue.trim() || undefined,
          lane: task.lane,
          off_board: false,
          on_fire: subtaskHook.trim() ? { command: subtaskHook.trim() } : undefined,
        },
      },
      `Added subtask to #${task.short_id}`
    )
    if (res) {
      setSubtaskText("")
      setSubtaskDue("")
      setSubtaskHook("")
    }
  }

  const toggleBoard = (boardName: string) => {
    const member = task.boards.includes(boardName)
    void controller.dispatch({
      op: "task_move",
      args: {
        id: task.id,
        clear_parent: false,
        add_board: member ? undefined : boardName,
        remove_board: member ? boardName : undefined,
      },
    })
  }

  return (
    <div
      className="drawer-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <aside className="drawer-panel" aria-label="Task details">
        <div className="between">
          <div className="row">
            <span className="badge mono">#{task.short_id}</span>
            <span className="badge">{task.status}</span>
            {task.recurrence && <span className="badge accent">{task.recurrence}</span>}
          </div>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onClose} aria-label="Close drawer">
            <X size={16} />
          </button>
        </div>

        <form className="drawer-section" onSubmit={(e) => void saveTitle(e)}>
          <label className="field-label" htmlFor="drawer-title">
            Title
          </label>
          <div className="row">
            <input
              id="drawer-title"
              className="input"
              style={{ flex: 1 }}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
            <button
              type="submit"
              className="btn btn-primary btn-sm"
              disabled={!title.trim() || title.trim() === task.text}
            >
              Save
            </button>
          </div>
        </form>

        <div className="drawer-section">
          <span className="field-label">Quick actions</span>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-sm"
              onClick={() =>
                void controller.dispatch(
                  task.status === "completed"
                    ? { op: "task_restore", args: { id: task.id } }
                    : { op: "task_complete", args: { id: task.id } }
                )
              }
            >
              {task.status === "completed" ? (
                <>
                  <RotateCcw size={13} /> Restore
                </>
              ) : (
                <>
                  <Check size={13} /> Complete
                </>
              )}
            </button>

            <button
              type="button"
              className="btn btn-sm"
              onClick={() =>
                void controller.dispatch({
                  op: "task_move",
                  args: {
                    id: task.id,
                    clear_parent: false,
                    lane: task.lane === "now" ? "later" : "now",
                  },
                })
              }
            >
              Move to {task.lane === "now" ? "Later" : "Now"}
            </button>

            <button
              type="button"
              className={`chip-toggle ${task.is_epic ? "active" : ""}`}
              onClick={() =>
                void controller.dispatch({
                  op: "task_set_epic",
                  args: { id: task.id, is_epic: !task.is_epic },
                })
              }
            >
              <Layers size={12} /> {task.is_epic ? "Epic" : "Make epic"}
            </button>

            <button
              type="button"
              className="btn btn-sm"
              onClick={() =>
                void controller.dispatch({
                  op: "task_set_hidden",
                  args: { id: task.id, hidden: !task.hidden },
                })
              }
            >
              {task.hidden ? <Eye size={13} /> : <EyeOff size={13} />}
              {task.hidden ? "Unhide" : "Hide"}
            </button>
          </div>
        </div>

        {parentTask && (
          <div className="drawer-section">
            <span className="field-label">Parent</span>
            <div className="between">
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onSelectTask(parentTask.id)}
              >
                #{parentTask.short_id} {parentTask.text}
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={() =>
                  void controller.dispatch({
                    op: "task_move",
                    args: { id: task.id, clear_parent: true },
                  })
                }
              >
                Unnest
              </button>
            </div>
          </div>
        )}

        <form className="drawer-section" onSubmit={(e) => void applySnooze(e)}>
          <span className="field-label">
            Schedule / Snooze {task.due_at ? `(${new Date(task.due_at).toLocaleString()})` : ""}
          </span>
          <div className="row">
            <input
              className="input"
              style={{ flex: 1 }}
              placeholder="e.g. +2h, tomorrow 09:00, next fri"
              value={snoozeInput}
              onChange={(e) => setSnoozeInput(e.target.value)}
            />
            <button type="submit" className="btn btn-sm" disabled={!snoozeInput.trim()}>
              <Clock size={13} /> Set
            </button>
          </div>
          <div className="row-wrap">
            {["1h", "tomorrow 09:00", "next mon 09:00"].map((preset) => (
              <button
                key={preset}
                type="button"
                className="btn btn-sm"
                onClick={() =>
                  void controller.dispatch(
                    { op: "task_snooze", args: { id: task.id, until: preset } },
                    `Snoozed to ${preset}`
                  )
                }
              >
                {preset}
              </button>
            ))}
          </div>
        </form>

        <div className="drawer-section">
          <span className="field-label">Boards (multi-board)</span>
          <div className="row-wrap">
            {snap.boards.map((board) => {
              const active = task.boards.includes(board.name)
              return (
                <button
                  key={board.id}
                  type="button"
                  className={`chip-toggle ${active ? "active" : ""}`}
                  onClick={() => toggleBoard(board.name)}
                >
                  {board.name}
                </button>
              )
            })}
          </div>
        </div>

        <div className="drawer-section">
          <span className="field-label">
            Subtasks ({task.children_done}/{task.children_total})
          </span>
          {subtasks.map((sub) => (
            <div key={sub.id} className="between" style={{ padding: "4px 0" }}>
              <button
                type="button"
                className="row"
                style={{ flex: 1, textAlign: "left" }}
                onClick={() => onSelectTask(sub.id)}
              >
                <span className="task-id">#{sub.short_id}</span>
                <span
                  style={{
                    textDecoration: sub.status === "completed" ? "line-through" : "none",
                  }}
                >
                  {sub.text}
                </span>
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() =>
                  void controller.dispatch(
                    sub.status === "completed"
                      ? { op: "task_restore", args: { id: sub.id } }
                      : { op: "task_complete", args: { id: sub.id } }
                  )
                }
              >
                {sub.status === "completed" ? "Undo" : "Done"}
              </button>
            </div>
          ))}

          <form onSubmit={(e) => void createSubtask(e)} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div className="row">
              <input
                className="input"
                style={{ flex: 1 }}
                placeholder="New subtask…"
                value={subtaskText}
                onChange={(e) => setSubtaskText(e.target.value)}
              />
              <button type="submit" className="btn btn-sm" disabled={!subtaskText.trim()}>
                <Plus size={13} /> Add
              </button>
            </div>
            <div className="row">
              <input
                className="input"
                style={{ width: 140, fontSize: 12, padding: "5px 8px" }}
                placeholder="Due (optional)"
                value={subtaskDue}
                onChange={(e) => setSubtaskDue(e.target.value)}
              />
              <input
                className="input mono"
                style={{ flex: 1, fontSize: 12, padding: "5px 8px" }}
                placeholder="--run hook (optional)"
                value={subtaskHook}
                onChange={(e) => setSubtaskHook(e.target.value)}
              />
            </div>
          </form>
        </div>

        <div style={{ marginTop: "auto", paddingTop: 12, borderTop: "1px solid var(--border-subtle)" }}>
          <button
            type="button"
            className="btn btn-danger"
            style={{ width: "100%" }}
            onClick={() => {
              void controller.dispatch(
                { op: "task_delete", args: { id: task.id } },
                `Deleted #${task.short_id}`
              )
              onClose()
            }}
          >
            <Trash2 size={14} /> Delete task
          </button>
        </div>
      </aside>
    </div>
  )
}
