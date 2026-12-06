import { useEffect, useState } from "react"
import { RotateCcw } from "lucide-react"
import { useTodoContext, useTodoSnapshot } from "../effect/bootstrap"

type ArchiveFilter = "all" | "done" | "removed"

export function ArchiveView() {
  const { controller } = useTodoContext()
  const snap = useTodoSnapshot()
  const [filter, setFilter] = useState<ArchiveFilter>("all")

  useEffect(() => {
    void controller.loadArchive({
      done: filter === "done",
      removed: filter === "removed",
      limit: 100,
    })
  }, [controller, filter])

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="view-header" style={{ marginBottom: 0 }}>
        <div>
          <h1 className="view-title">Archive</h1>
          <div className="view-subtitle">Completed and removed tasks with one-click restore</div>
        </div>

        <div className="row">
          {(["all", "done", "removed"] as const).map((key) => (
            <button
              key={key}
              type="button"
              className={`chip-toggle ${filter === key ? "active" : ""}`}
              onClick={() => setFilter(key)}
            >
              {key === "all" ? "All" : key === "done" ? "Completed" : "Removed"}
            </button>
          ))}
        </div>
      </div>

      <section className="card">
        {snap.archive.length === 0 ? (
          <div className="empty-state">No archived tasks matching this filter.</div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {snap.archive.map((task) => (
              <div
                key={task.id}
                className="between"
                style={{
                  padding: "10px 12px",
                  borderRadius: 10,
                  background: "var(--bg-elevated)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  <div className="row">
                    <span className="task-id">#{task.short_id}</span>
                    <span style={{ fontWeight: 550 }}>{task.text}</span>
                    <span
                      className={`badge ${task.status === "completed" ? "ok" : "danger"}`}
                    >
                      {task.status}
                    </span>
                    {task.board && <span className="badge">{task.board}</span>}
                  </div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    {task.completed_at
                      ? `Completed ${new Date(task.completed_at).toLocaleString()}`
                      : `Created ${new Date(task.created_at).toLocaleString()}`}
                  </div>
                </div>

                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    void controller.dispatch(
                      { op: "task_restore", args: { id: task.id } },
                      `Restored #${task.short_id}`
                    )
                  }
                >
                  <RotateCcw size={13} /> Restore
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
