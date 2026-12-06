import { useState, type FormEvent } from "react"
import {
  AlarmClock,
  Bell,
  BellOff,
  Flame,
  Pause,
  Play,
  Plus,
  Square,
  Timer,
} from "lucide-react"
import { useTodoContext, useTodoSnapshot } from "../effect/bootstrap"
import { formatCountdown, formatRemainingMs } from "../utils/time"

interface TimersViewProps {
  readonly nowMs: number
}

export function TimersView({ nowMs }: TimersViewProps) {
  const { controller } = useTodoContext()
  const snap = useTodoSnapshot()

  const [focusDuration, setFocusDuration] = useState("25m")
  const [focusName, setFocusName] = useState("")
  const [focusEpic, setFocusEpic] = useState(false)

  const [alarmMode, setAlarmMode] = useState<"timer" | "alarm">("timer")
  const [when, setWhen] = useState("15m")
  const [label, setLabel] = useState("")
  const [repeat, setRepeat] = useState("")
  const [sound, setSound] = useState("chime")
  const [hookCmd, setHookCmd] = useState("")
  const [hookCwd, setHookCwd] = useState("")

  const focus = snap.summary?.active_focus ?? null

  const startFocus = async (e: FormEvent) => {
    e.preventDefault()
    if (!focusDuration.trim()) return
    await controller.dispatch(
      {
        op: "focus_start",
        args: {
          duration: focusDuration.trim(),
          name: focusName.trim() || undefined,
          group_epic: focusEpic,
        },
      },
      `Focus started (${focusDuration.trim()})`
    )
    setFocusName("")
  }

  const createTimerOrAlarm = async (e: FormEvent) => {
    e.preventDefault()
    if (!when.trim()) return
    const onFire = hookCmd.trim()
      ? { command: hookCmd.trim(), cwd: hookCwd.trim() || undefined }
      : undefined
    if (alarmMode === "timer") {
      await controller.dispatch(
        {
          op: "timer_start",
          args: {
            duration: when.trim(),
            label: label.trim() || undefined,
            sound: sound.trim() || undefined,
            on_fire: onFire,
          },
        },
        `Timer started (${when.trim()})`
      )
    } else {
      await controller.dispatch(
        {
          op: "alarm_create",
          args: {
            at: when.trim(),
            label: label.trim() || undefined,
            repeat: repeat.trim() || undefined,
            sound: sound.trim() || undefined,
            on_fire: onFire,
          },
        },
        `Alarm armed (${when.trim()})`
      )
    }
    setLabel("")
    setHookCmd("")
    setHookCwd("")
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
      <div className="view-header" style={{ marginBottom: 0 }}>
        <div>
          <h1 className="view-title">Timers, Alarms & Focus</h1>
          <div className="view-subtitle">
            Sleep-efficient daemon scheduler with native notifications, chimes & --run hooks
          </div>
        </div>
      </div>

      <div className="two-col">
        <section className="card">
          <div className="between">
            <div className="row">
              <Flame size={16} color="var(--warn)" />
              <strong>Focus session</strong>
            </div>
            {focus && <span className="badge warn">active</span>}
          </div>

          {focus ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div>
                <div style={{ fontSize: 15, fontWeight: 600 }}>{focus.name}</div>
                <div className="mono" style={{ fontSize: 34, fontWeight: 700, marginTop: 4 }}>
                  {formatCountdown(focus.ends_at, nowMs)}
                </div>
              </div>
              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    void controller.dispatch(
                      { op: "focus_extend", args: { duration: "15m" } },
                      "Extended focus +15m"
                    )
                  }
                >
                  +15m
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    void controller.dispatch(
                      { op: "focus_extend", args: { duration: "30m" } },
                      "Extended focus +30m"
                    )
                  }
                >
                  +30m
                </button>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={() => void controller.dispatch({ op: "focus_stop" }, "Focus stopped")}
                >
                  <Square size={12} /> Stop
                </button>
              </div>
            </div>
          ) : (
            <>
              <div className="row-wrap">
                {[
                  { d: "25m", n: "Pomodoro" },
                  { d: "45m", n: "Deep work" },
                  { d: "90m", n: "Flow block" },
                ].map((preset) => (
                  <button
                    key={preset.d}
                    type="button"
                    className="btn btn-sm"
                    onClick={() =>
                      void controller.dispatch(
                        {
                          op: "focus_start",
                          args: { duration: preset.d, name: preset.n, group_epic: focusEpic },
                        },
                        `Started ${preset.n} (${preset.d})`
                      )
                    }
                  >
                    <Play size={12} /> {preset.d} {preset.n}
                  </button>
                ))}
              </div>

              <form onSubmit={(e) => void startFocus(e)} style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                <div className="row">
                  <input
                    className="input"
                    style={{ width: 92 }}
                    placeholder="25m"
                    value={focusDuration}
                    onChange={(e) => setFocusDuration(e.target.value)}
                  />
                  <input
                    className="input"
                    style={{ flex: 1 }}
                    placeholder="Session name (optional)"
                    value={focusName}
                    onChange={(e) => setFocusName(e.target.value)}
                  />
                  <button type="submit" className="btn btn-primary btn-sm">
                    Start
                  </button>
                </div>
                <label className="row" style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
                  <input
                    type="checkbox"
                    checked={focusEpic}
                    onChange={(e) => setFocusEpic(e.target.checked)}
                  />
                  Auto-group tasks added during session under an Epic (--epic)
                </label>
              </form>
            </>
          )}
        </section>

        <section className="card">
          <div className="between">
            <div className="row">
              {alarmMode === "timer" ? <Timer size={16} /> : <AlarmClock size={16} />}
              <strong>New {alarmMode === "timer" ? "timer" : "alarm"}</strong>
            </div>
            <div className="row">
              <button
                type="button"
                className={`chip-toggle ${alarmMode === "timer" ? "active" : ""}`}
                onClick={() => {
                  setAlarmMode("timer")
                  setWhen("15m")
                }}
              >
                Timer
              </button>
              <button
                type="button"
                className={`chip-toggle ${alarmMode === "alarm" ? "active" : ""}`}
                onClick={() => {
                  setAlarmMode("alarm")
                  setWhen("09:00")
                }}
              >
                Alarm
              </button>
            </div>
          </div>

          {alarmMode === "timer" && (
            <div className="row-wrap">
              {["5m", "10m", "15m", "25m", "1h"].map((preset) => (
                <button
                  key={preset}
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    void controller.dispatch(
                      { op: "timer_start", args: { duration: preset } },
                      `Timer ${preset} started`
                    )
                  }
                >
                  <Plus size={11} /> {preset}
                </button>
              ))}
            </div>
          )}

          <form onSubmit={(e) => void createTimerOrAlarm(e)} style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            <div className="row">
              <input
                className="input"
                style={{ width: 130 }}
                placeholder={alarmMode === "timer" ? "15m, 1h30m" : "09:00, tomorrow 8:30"}
                value={when}
                onChange={(e) => setWhen(e.target.value)}
              />
              <input
                className="input"
                style={{ flex: 1 }}
                placeholder="Label (optional)"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
              />
            </div>
            <div className="row">
              {alarmMode === "alarm" && (
                <input
                  className="input"
                  style={{ width: 130, fontSize: 12.5 }}
                  placeholder="Repeat: weekdays"
                  value={repeat}
                  onChange={(e) => setRepeat(e.target.value)}
                />
              )}
              <input
                className="input"
                style={{ width: 130, fontSize: 12.5 }}
                placeholder="Sound: chime|none"
                value={sound}
                onChange={(e) => setSound(e.target.value)}
              />
              <input
                className="input mono"
                style={{ flex: 1, fontSize: 12.5 }}
                placeholder="--run command (optional)"
                value={hookCmd}
                onChange={(e) => setHookCmd(e.target.value)}
              />
            </div>
            {hookCmd.trim() && (
              <input
                className="input mono"
                style={{ fontSize: 12.5 }}
                placeholder="--cwd working directory (optional)"
                value={hookCwd}
                onChange={(e) => setHookCwd(e.target.value)}
              />
            )}
            <div className="row">
              <button type="submit" className="btn btn-primary btn-sm">
                <Bell size={13} /> {alarmMode === "timer" ? "Start timer" : "Arm alarm"}
              </button>
            </div>
          </form>
        </section>
      </div>

      <section className="card">
        <div className="between">
          <strong>Active alarms & timers</strong>
          <span className="badge">{snap.alarms.length}</span>
        </div>

        {snap.alarms.length === 0 ? (
          <div className="empty-state">No armed timers or alarms. Start a quick preset above.</div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {snap.alarms.map((alarm) => (
              <div
                key={alarm.id}
                className="between"
                style={{
                  padding: "10px 12px",
                  borderRadius: 10,
                  background: "var(--bg-elevated)",
                  border:
                    alarm.status === "ringing"
                      ? "1px solid var(--danger)"
                      : "1px solid var(--border-subtle)",
                  flexWrap: "wrap",
                }}
              >
                <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
                  <div className="row">
                    <span className="task-id">#{alarm.short_id}</span>
                    <span style={{ fontWeight: 600 }}>{alarm.label}</span>
                    <span
                      className={`badge ${
                        alarm.status === "ringing"
                          ? "danger"
                          : alarm.status === "paused"
                          ? "warn"
                          : "ok"
                      }`}
                    >
                      {alarm.status}
                    </span>
                    <span className="badge">{alarm.kind}</span>
                    {alarm.recurrence && <span className="badge accent">{alarm.recurrence}</span>}
                  </div>
                  {alarm.on_fire && (
                    <div className="mono" style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                      hook: {alarm.on_fire.command}
                    </div>
                  )}
                </div>

                <div className="row-wrap">
                  <span className="mono" style={{ fontSize: 16, fontWeight: 650, marginRight: 6 }}>
                    {alarm.status === "paused"
                      ? formatRemainingMs(alarm.remaining_ms)
                      : alarm.status === "ringing"
                      ? "RINGING"
                      : formatCountdown(alarm.fires_at, nowMs)}
                  </span>

                  {alarm.status === "armed" && (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        void controller.dispatch({
                          op: "alarm_action",
                          args: { id: alarm.id, action: { kind: "pause" } },
                        })
                      }
                    >
                      <Pause size={12} /> Pause
                    </button>
                  )}

                  {alarm.status === "paused" && (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        void controller.dispatch({
                          op: "alarm_action",
                          args: { id: alarm.id, action: { kind: "resume" } },
                        })
                      }
                    >
                      <Play size={12} /> Resume
                    </button>
                  )}

                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() =>
                      void controller.dispatch(
                        {
                          op: "alarm_action",
                          args: {
                            id: alarm.id,
                            action: { kind: "snooze", duration: "5m" },
                          },
                        },
                        `Snoozed "${alarm.label}" +5m`
                      )
                    }
                  >
                    +5m
                  </button>

                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={() =>
                      void controller.dispatch(
                        {
                          op: "alarm_action",
                          args: { id: alarm.id, action: { kind: "dismiss" } },
                        },
                        `Dismissed "${alarm.label}"`
                      )
                    }
                  >
                    <BellOff size={12} /> Dismiss
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
