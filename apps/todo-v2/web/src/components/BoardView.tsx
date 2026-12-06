import { useMemo, useState, type DragEvent, type FormEvent } from "react"
import {
  CalendarClock,
  Check,
  EyeOff,
  FolderKanban,
  Layers,
  Plus,
  Repeat,
  Terminal,
} from "lucide-react"
import type { Lane, Priority, TaskView } from "../generated"
import { useTodoContext, useTodoSnapshot } from "../effect/bootstrap"
import { formatDueLabel } from "../utils/time"

interface BoardViewProps {
  readonly nowMs: number
  readonly selectedTaskId: string | null
  readonly onSelectTask: (taskId: string) => void
  readonly draggingTaskId: string | null
  readonly onDragTaskChange: (taskId: string | null) => void
}

type DropZone = "before" | "after" | "nest"

export function BoardView({
  nowMs,
  selectedTaskId,
  onSelectTask,
  draggingTaskId,
  onDragTaskChange,
}: BoardViewProps) {
  const { controller } = useTodoContext()
  const snap = useTodoSnapshot()

  const [text, setText] = useState("")
  const [due, setDue] = useState("")
  const [repeat, setRepeat] = useState("")
  const [priority, setPriority] = useState<Priority>("none")
  const [lane, setLane] = useState<Lane>("now")
  const [isEpic, setIsEpic] = useState(false)
  const [showAdvanced, setShowAdvanced] = useState(false)
  const [sound, setSound] = useState("")
  const [hookCmd, setHookCmd] = useState("")

  const [laneDragOver, setLaneDragOver] = useState<Lane | null>(null)
  const [taskDropTarget, setTaskDropTarget] = useState<{
    readonly id: string
    readonly zone: DropZone
  } | null>(null)

  const handleQuickAdd = async (e: FormEvent) => {
    e.preventDefault()
    const trimmed = text.trim()
    if (!trimmed) return
    const res = await controller.dispatch(
      {
        op: "task_create",
        args: {
          text: trimmed,
          is_epic: isEpic,
          priority,
          due: due.trim() || undefined,
          repeat: repeat.trim() || undefined,
          lane,
          off_board: false,
          sound: sound.trim() || undefined,
          on_fire: hookCmd.trim() ? { command: hookCmd.trim() } : undefined,
        },
      },
      `Added "${trimmed}"`
    )
    if (res) {
      setText("")
      setDue("")
      setRepeat("")
      setIsEpic(false)
      setPriority("none")
      setSound("")
      setHookCmd("")
    }
  }

  const { childrenByParent, rootsByLane } = useMemo(() => {
    const taskIds = new Set(snap.tasks.map((t) => t.id))
    const byParent = new Map<string, Array<TaskView>>()
    const roots: Record<Lane, Array<TaskView>> = { now: [], later: [] }

    for (const task of snap.tasks) {
      if (task.parent_id && taskIds.has(task.parent_id)) {
        const list = byParent.get(task.parent_id) ?? []
        list.push(task)
        byParent.set(task.parent_id, list)
      } else {
        roots[task.lane].push(task)
      }
    }

    const sortSiblings = (a: TaskView, b: TaskView) =>
      a.position !== b.position ? a.position - b.position : a.short_id - b.short_id

    roots.now.sort(sortSiblings)
    roots.later.sort(sortSiblings)
    for (const list of byParent.values()) {
      list.sort(sortSiblings)
    }

    return { childrenByParent: byParent, rootsByLane: roots }
  }, [snap.tasks])

  const handleCardDragOver = (e: DragEvent<HTMLDivElement>, target: TaskView) => {
    if (!draggingTaskId || draggingTaskId === target.id) return
    e.preventDefault()
    e.stopPropagation()
    const rect = e.currentTarget.getBoundingClientRect()
    const relY = (e.clientY - rect.top) / Math.max(rect.height, 1)
    let zone: DropZone = relY < 0.5 ? "before" : "after"
    if (relY > 0.28 && relY < 0.72) {
      zone = "nest"
    }
    setTaskDropTarget({ id: target.id, zone })
    setLaneDragOver(null)
  }

  const handleCardDrop = async (e: DragEvent<HTMLDivElement>, target: TaskView) => {
    e.preventDefault()
    e.stopPropagation()
    const sourceId = draggingTaskId ?? e.dataTransfer.getData("text/todo-task-id")
    const drop = taskDropTarget
    setTaskDropTarget(null)
    setLaneDragOver(null)
    onDragTaskChange(null)
    if (!sourceId || sourceId === target.id || !drop) return

    if (drop.zone === "nest") {
      await controller.dispatch(
        {
          op: "task_move",
          args: {
            id: sourceId,
            parent: target.id,
            clear_parent: false,
            lane: target.lane,
          },
        },
        `Nested under #${target.short_id}`
      )
      return
    }

    const sourceTask = snap.tasks.find((t) => t.id === sourceId)
    if (sourceTask && sourceTask.lane !== target.lane) {
      await controller.dispatch({
        op: "task_move",
        args: {
          id: sourceId,
          parent: target.parent_id ?? undefined,
          clear_parent: target.parent_id === null,
          lane: target.lane,
        },
      })
    }

    await controller.dispatch({
      op: "task_reorder",
      args: {
        id: sourceId,
        placement:
          drop.zone === "before"
            ? { kind: "before", target: target.id }
            : { kind: "after", target: target.id },
      },
    })
  }

  const handleLaneDrop = async (e: DragEvent<HTMLDivElement>, targetLane: Lane) => {
    e.preventDefault()
    const sourceId = draggingTaskId ?? e.dataTransfer.getData("text/todo-task-id")
    setLaneDragOver(null)
    setTaskDropTarget(null)
    onDragTaskChange(null)
    if (!sourceId) return

    await controller.dispatch(
      {
        op: "task_move",
        args: {
          id: sourceId,
          clear_parent: true,
          lane: targetLane,
        },
      },
      `Moved to ${targetLane === "now" ? "Now" : "Later"}`
    )
  }

  const renderTaskTree = (task: TaskView): React.ReactNode => {
    const dueInfo = formatDueLabel(task.due_at, nowMs)
    const children = childrenByParent.get(task.id) ?? []
    const dropClass =
      taskDropTarget?.id === task.id ? `drag-${taskDropTarget.zone}` : ""
    const isDone = task.status === "completed"

    return (
      <div key={task.id} style={{ display: "flex", flexDirection: "column", gap: 6 }}>
        <div
          className={`task-card ${selectedTaskId === task.id ? "selected" : ""} ${
            isDone ? "completed" : ""
          } ${dropClass}`}
          draggable
          onDragStart={(e) => {
            e.dataTransfer.setData("text/todo-task-id", task.id)
            e.dataTransfer.effectAllowed = "move"
            onDragTaskChange(task.id)
          }}
          onDragEnd={() => {
            onDragTaskChange(null)
            setTaskDropTarget(null)
            setLaneDragOver(null)
          }}
          onDragOver={(e) => handleCardDragOver(e, task)}
          onDragLeave={() => {
            if (taskDropTarget?.id === task.id) setTaskDropTarget(null)
          }}
          onDrop={(e) => void handleCardDrop(e, task)}
        >
          <button
            type="button"
            className={`task-check ${isDone ? "done" : ""}`}
            aria-label={isDone ? `Restore ${task.text}` : `Complete ${task.text}`}
            onClick={(e) => {
              e.stopPropagation()
              void controller.dispatch(
                isDone
                  ? { op: "task_restore", args: { id: task.id } }
                  : { op: "task_complete", args: { id: task.id } }
              )
            }}
          >
            {isDone && <Check size={12} strokeWidth={3} />}
          </button>

          <button
            type="button"
            className="task-body"
            onClick={() => onSelectTask(task.id)}
          >
            <div className="task-title-row">
              <span className="task-id">#{task.short_id}</span>
              {task.priority !== "none" && (
                <span
                  className={`priority-dot priority-${task.priority}`}
                  title={`Priority: ${task.priority}`}
                />
              )}
              <span className="task-text">{task.text}</span>
              {task.is_epic && (
                <span className="badge accent">
                  epic {task.children_done}/{task.children_total}
                </span>
              )}
              {!task.is_epic && task.children_total > 0 && (
                <span className="badge">
                  {task.children_done}/{task.children_total}
                </span>
              )}
            </div>

            {(dueInfo || task.recurrence || task.hidden || (snap.allBoards && task.boards.length > 0)) && (
              <div className="task-meta-row">
                {dueInfo && (
                  <span className={`badge ${dueInfo.overdue ? "danger" : ""}`}>
                    <CalendarClock size={11} style={{ marginRight: 3, verticalAlign: "-1px" }} />
                    {dueInfo.label}
                  </span>
                )}
                {task.recurrence && (
                  <span className="badge">
                    <Repeat size={10} style={{ marginRight: 3, verticalAlign: "-1px" }} />
                    {task.recurrence}
                  </span>
                )}
                {task.hidden && (
                  <span className="badge">
                    <EyeOff size={10} style={{ marginRight: 3, verticalAlign: "-1px" }} />
                    hidden
                  </span>
                )}
                {snap.allBoards &&
                  task.boards.map((b) => (
                    <span key={b} className="badge">
                      <FolderKanban size={10} style={{ marginRight: 3, verticalAlign: "-1px" }} />
                      {b}
                    </span>
                  ))}
              </div>
            )}
          </button>
        </div>

        {children.length > 0 && (
          <div className="task-children">{children.map(renderTaskTree)}</div>
        )}
      </div>
    )
  }

  const activeBoardTitle = snap.allBoards
    ? "All boards"
    : snap.summary?.active_board
    ? snap.summary.active_board
    : "Inbox"

  return (
    <div>
      <div className="view-header">
        <div>
          <h1 className="view-title">{activeBoardTitle}</h1>
          <div className="view-subtitle">
            {snap.summary?.pending_count ?? snap.tasks.length} open
            {snap.summary && snap.summary.overdue_count > 0
              ? ` · ${snap.summary.overdue_count} overdue`
              : ""}
            {" · Drag cards to reorder, drop on middle to nest, or drop onto a lane/board"}
          </div>
        </div>

        <div className="row-wrap">
          <button
            type="button"
            className={`chip-toggle ${snap.allBoards ? "active" : ""}`}
            onClick={() => void controller.setFilters({ allBoards: !snap.allBoards })}
          >
            All boards
          </button>
          <button
            type="button"
            className={`chip-toggle ${snap.includeCompleted ? "active" : ""}`}
            onClick={() =>
              void controller.setFilters({ includeCompleted: !snap.includeCompleted })
            }
          >
            Show done
          </button>
          <button
            type="button"
            className={`chip-toggle ${snap.includeHidden ? "active" : ""}`}
            onClick={() => void controller.setFilters({ includeHidden: !snap.includeHidden })}
          >
            Show hidden
          </button>
        </div>
      </div>

      <form className="quick-add" onSubmit={(e) => void handleQuickAdd(e)}>
        <div className="quick-add-row">
          <Plus size={16} color="var(--text-muted)" />
          <input
            className="quick-add-input"
            placeholder="Add task… (due & recurrence parsed natively by todod)"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
          <button type="submit" className="btn btn-primary btn-sm" disabled={!text.trim()}>
            Add
          </button>
        </div>

        <div className="quick-add-meta">
          <input
            className="input"
            style={{ width: 170, padding: "4px 8px", fontSize: 12 }}
            placeholder="Due: tomorrow 09:00, 2h"
            value={due}
            onChange={(e) => setDue(e.target.value)}
          />
          <input
            className="input"
            style={{ width: 145, padding: "4px 8px", fontSize: 12 }}
            placeholder="Repeat: weekdays"
            value={repeat}
            onChange={(e) => setRepeat(e.target.value)}
          />
          <select
            className="select"
            style={{ padding: "4px 8px", fontSize: 12 }}
            aria-label="Priority"
            value={priority}
            onChange={(e) => setPriority(e.target.value as Priority)}
          >
            <option value="none">Priority: none</option>
            <option value="low">Low</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
          </select>
          <select
            className="select"
            style={{ padding: "4px 8px", fontSize: 12 }}
            aria-label="Lane"
            value={lane}
            onChange={(e) => setLane(e.target.value as Lane)}
          >
            <option value="now">Lane: Now</option>
            <option value="later">Lane: Later</option>
          </select>
          <button
            type="button"
            className={`chip-toggle ${isEpic ? "active" : ""}`}
            onClick={() => setIsEpic((v) => !v)}
          >
            <Layers size={12} />
            Epic
          </button>
          <button
            type="button"
            className={`chip-toggle ${showAdvanced ? "active" : ""}`}
            onClick={() => setShowAdvanced((v) => !v)}
          >
            <Terminal size={12} />
            Sound / Hook
          </button>
        </div>

        {showAdvanced && (
          <div className="quick-add-meta">
            <input
              className="input"
              style={{ width: 180, padding: "4px 8px", fontSize: 12 }}
              placeholder="Sound: chime | none | /path.wav"
              value={sound}
              onChange={(e) => setSound(e.target.value)}
            />
            <input
              className="input mono"
              style={{ flex: 1, minWidth: 200, padding: "4px 8px", fontSize: 12 }}
              placeholder="--run hook command on reminder fire"
              value={hookCmd}
              onChange={(e) => setHookCmd(e.target.value)}
            />
          </div>
        )}
      </form>

      <div className="lanes-grid">
        {(["now", "later"] as const).map((laneKey) => {
          const items = rootsByLane[laneKey]
          return (
            <div
              key={laneKey}
              className={`lane-col ${laneDragOver === laneKey ? "drag-over" : ""}`}
              onDragOver={(e) => {
                if (!draggingTaskId) return
                e.preventDefault()
                setLaneDragOver(laneKey)
              }}
              onDragLeave={() => {
                if (laneDragOver === laneKey) setLaneDragOver(null)
              }}
              onDrop={(e) => void handleLaneDrop(e, laneKey)}
            >
              <div className="lane-header">
                <span>{laneKey === "now" ? "Now" : "Later"}</span>
                <span className="badge">{items.length}</span>
              </div>

              {items.length === 0 ? (
                <div className="empty-state">
                  Drop a task here or add one to {laneKey === "now" ? "Now" : "Later"}
                </div>
              ) : (
                items.map(renderTaskTree)
              )}
            </div>
          )
        })}
      </div>
    </div>
  )
}
