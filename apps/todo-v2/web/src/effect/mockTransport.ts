import { Effect, Layer, PubSub, Stream } from "effect"
import {
  PROTOCOL_VERSION,
  type AlarmView,
  type BoardView,
  type Command,
  type CommandResult,
  type ConfigEntry,
  type EntityRef,
  type Event,
  type FocusView,
  type Lane,
  type Priority,
  type Query,
  type QueryResult,
  type StatusSummary,
  type TaskView,
} from "../generated"
import { RpcError, type TodoClientError } from "./errors"
import { TodoTransport } from "./transport"

const uuid = (n: number): string =>
  `01960000-0000-7000-8000-${String(n).padStart(12, "0")}`

const parseDurationMs = (raw: string): number => {
  const match = raw.trim().match(/^(\d+)\s*(s|m|h|d)?$/i)
  if (!match) return 25 * 60_000
  const val = Number(match[1])
  const unit = (match[2] ?? "m").toLowerCase()
  if (unit === "s") return val * 1_000
  if (unit === "h") return val * 3_600_000
  if (unit === "d") return val * 86_400_000
  return val * 60_000
}

const parseDueIso = (raw?: string): string | null => {
  if (!raw || !raw.trim()) return null
  const trimmed = raw.trim().toLowerCase()
  const now = Date.now()
  if (/^\d+\s*[smhd]$/.test(trimmed)) {
    return new Date(now + parseDurationMs(trimmed)).toISOString()
  }
  if (trimmed === "today") {
    const d = new Date(now)
    d.setHours(18, 0, 0, 0)
    return d.toISOString()
  }
  if (trimmed === "tomorrow" || trimmed === "morgen") {
    const d = new Date(now + 86_400_000)
    d.setHours(9, 0, 0, 0)
    return d.toISOString()
  }
  const parsed = Date.parse(raw)
  return Number.isNaN(parsed) ? new Date(now + 3_600_000).toISOString() : new Date(parsed).toISOString()
}

interface MockState {
  seq: number
  nextShortId: number
  nextAlarmShortId: number
  activeBoard: string | null
  boards: Array<{ id: string; name: string }>
  tasks: Array<TaskView>
  alarms: Array<AlarmView>
  focus: FocusView | null
  config: Array<ConfigEntry>
  undoStack: Array<{ description: string; tasks: Array<TaskView> }>
  redoStack: Array<{ description: string; tasks: Array<TaskView> }>
}

const createInitialState = (): MockState => {
  const now = Date.now()
  const epicId = uuid(1)
  return {
    seq: 4,
    nextShortId: 6,
    nextAlarmShortId: 3,
    activeBoard: "work",
    boards: [
      { id: uuid(900), name: "work" },
      { id: uuid(901), name: "personal" },
    ],
    tasks: [
      {
        id: epicId,
        short_id: 1,
        parent_id: null,
        text: "Ship todo-v2 Web & Desktop GUI",
        is_epic: true,
        priority: "high",
        status: "pending",
        due_at: new Date(now + 4 * 3_600_000).toISOString(),
        board: "work",
        boards: ["work"],
        lane: "now",
        position: 0,
        hidden: false,
        children_done: 1,
        children_total: 2,
        created_at: new Date(now - 7_200_000).toISOString(),
        completed_at: null,
      },
      {
        id: uuid(2),
        short_id: 2,
        parent_id: epicId,
        text: "Expose POST /rpc + /ws in todod",
        is_epic: false,
        priority: "medium",
        status: "completed",
        due_at: null,
        board: "work",
        boards: ["work"],
        lane: "now",
        position: 0,
        hidden: false,
        children_done: 0,
        children_total: 0,
        created_at: new Date(now - 6_000_000).toISOString(),
        completed_at: new Date(now - 1_800_000).toISOString(),
      },
      {
        id: uuid(3),
        short_id: 3,
        parent_id: epicId,
        text: "Wire Effect-TS transport & live SubscriptionRef store",
        is_epic: false,
        priority: "high",
        status: "pending",
        due_at: new Date(now + 2 * 3_600_000).toISOString(),
        board: "work",
        boards: ["work"],
        lane: "now",
        position: 1,
        hidden: false,
        children_done: 0,
        children_total: 0,
        created_at: new Date(now - 5_000_000).toISOString(),
        completed_at: null,
      },
      {
        id: uuid(4),
        short_id: 4,
        parent_id: null,
        text: "Review recurring weekday standup alarm",
        is_epic: false,
        priority: "low",
        status: "pending",
        due_at: new Date(now + 26 * 3_600_000).toISOString(),
        board: "work",
        boards: ["work"],
        lane: "later",
        position: 0,
        hidden: false,
        children_done: 0,
        children_total: 0,
        recurrence: "weekdays",
        created_at: new Date(now - 3_600_000).toISOString(),
        completed_at: null,
      },
      {
        id: uuid(5),
        short_id: 5,
        parent_id: null,
        text: "Buy espresso beans",
        is_epic: false,
        priority: "none",
        status: "pending",
        due_at: null,
        board: "personal",
        boards: ["personal"],
        lane: "now",
        position: 0,
        hidden: false,
        children_done: 0,
        children_total: 0,
        created_at: new Date(now - 2_000_000).toISOString(),
        completed_at: null,
      },
    ],
    alarms: [
      {
        id: uuid(501),
        short_id: 1,
        kind: "timer",
        task_id: null,
        label: "Tea timer",
        fires_at: new Date(now + 12 * 60_000).toISOString(),
        remaining_ms: null,
        status: "armed",
        sound: "chime",
        on_fire: null,
      },
      {
        id: uuid(502),
        short_id: 2,
        kind: "alarm",
        task_id: null,
        label: "Daily standup",
        fires_at: new Date(now + 20 * 3_600_000).toISOString(),
        remaining_ms: null,
        status: "armed",
        sound: "chime",
        recurrence: "weekdays",
        on_fire: null,
      },
    ],
    focus: null,
    config: [
      { key: "default_snooze", value: "5m" },
      { key: "theme", value: "obsidian" },
    ],
    undoStack: [],
    redoStack: [],
  }
}

export const MockTransportLive = Layer.effect(
  TodoTransport,
  Effect.gen(function* () {
    const state = createInitialState()
    const pubsub = yield* PubSub.unbounded<Event>()

    const recomputeEpicCounters = () => {
      for (const task of state.tasks) {
        const children = state.tasks.filter(
          (t) => t.parent_id === task.id && t.status !== "removed"
        )
        task.children_total = children.length
        task.children_done = children.filter((t) => t.status === "completed").length
      }
    }

    const matchRef = (task: TaskView, ref: EntityRef): boolean =>
      typeof ref === "number" ? task.short_id === ref : task.id === ref

    const matchAlarmRef = (alarm: AlarmView, ref: EntityRef): boolean =>
      typeof ref === "number" ? alarm.short_id === ref : alarm.id === ref

    const buildSummary = (): StatusSummary => {
      recomputeEpicCounters()
      const nowMs = Date.now()
      const visiblePending = state.tasks.filter(
        (t) =>
          t.status === "pending" &&
          !t.hidden &&
          (state.activeBoard === null || t.boards.includes(state.activeBoard))
      )
      const overdueCount = visiblePending.filter(
        (t) => t.due_at !== null && Date.parse(t.due_at) < nowMs
      ).length
      const armed = state.alarms
        .filter((a) => a.status === "armed" && a.fires_at !== null)
        .sort((a, b) => Date.parse(a.fires_at!) - Date.parse(b.fires_at!))
      return {
        seq: state.seq,
        active_board: state.activeBoard,
        boards: state.boards.map((b) => b.name),
        active_focus: state.focus,
        next_alarm: armed[0] ?? null,
        ringing_alarms: state.alarms.filter((a) => a.status === "ringing"),
        paused_alarms: state.alarms.filter((a) => a.status === "paused"),
        overdue_count: overdueCount,
        pending_count: visiblePending.length,
        now_tasks: visiblePending
          .filter((t) => t.lane === "now")
          .slice(0, 5)
          .map((t) => ({
            id: t.id,
            short_id: t.short_id,
            text: t.text,
            priority: t.priority,
            due_at: t.due_at,
          })),
      }
    }

    const pushUndo = (description: string) => {
      state.undoStack.push({
        description,
        tasks: structuredClone(state.tasks),
      })
      state.redoStack = []
    }

    const emitStateChanged = Effect.fnUntraced(function* () {
      state.seq += 1
      const summary = buildSummary()
      yield* PubSub.publish(pubsub, {
        event: "state_changed",
        data: { seq: state.seq, summary },
      })
      return state.seq
    })

    const command = Effect.fn("MockTransport.command")(function* (
      cmd: Command
    ): Effect.fn.Return<CommandResult, TodoClientError> {
      switch (cmd.op) {
        case "task_create": {
          pushUndo(`create ${cmd.args.text}`)
          const parent = cmd.args.parent
            ? state.tasks.find((t) => matchRef(t, cmd.args.parent!))
            : undefined
          const targetBoard = cmd.args.off_board
            ? null
            : (cmd.args.board ?? parent?.board ?? state.activeBoard)
          if (targetBoard && !state.boards.some((b) => b.name === targetBoard)) {
            state.boards.push({ id: uuid(900 + state.boards.length + 1), name: targetBoard })
          }
          const shortId = state.nextShortId++
          const siblings = state.tasks.filter(
            (t) => t.parent_id === (parent?.id ?? null) && t.lane === cmd.args.lane
          )
          const task: TaskView = {
            id: uuid(100 + shortId),
            short_id: shortId,
            parent_id: parent?.id ?? null,
            text: cmd.args.text.trim(),
            is_epic: cmd.args.is_epic,
            priority: cmd.args.priority as Priority,
            status: "pending",
            due_at: parseDueIso(cmd.args.due),
            board: targetBoard,
            boards: targetBoard ? [targetBoard] : [],
            lane: cmd.args.lane as Lane,
            position: siblings.length,
            hidden: false,
            children_done: 0,
            children_total: 0,
            recurrence: cmd.args.repeat,
            created_at: new Date().toISOString(),
            completed_at: null,
          }
          state.tasks.push(task)
          const seq = yield* emitStateChanged()
          return { op: "task_created", data: { task: structuredClone(task), seq } }
        }
        case "task_complete": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`complete #${task.short_id}`)
          const nowIso = new Date().toISOString()
          const markSubtree = (id: string) => {
            for (const t of state.tasks) {
              if (t.id === id && t.status === "pending") {
                t.status = "completed"
                t.completed_at = nowIso
              }
              if (t.parent_id === id) {
                markSubtree(t.id)
              }
            }
          }
          markSubtree(task.id)
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_delete": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`delete #${task.short_id}`)
          task.status = "removed"
          const seq = yield* emitStateChanged()
          return {
            op: "task_deleted",
            data: { id: task.id, short_id: task.short_id, seq },
          }
        }
        case "task_restore": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`restore #${task.short_id}`)
          task.status = "pending"
          task.completed_at = null
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_edit": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`edit #${task.short_id}`)
          task.text = cmd.args.text.trim()
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_snooze": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`snooze #${task.short_id}`)
          task.due_at = parseDueIso(cmd.args.until)
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_move": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`move #${task.short_id}`)
          if (cmd.args.clear_parent) {
            task.parent_id = null
          } else if (cmd.args.parent !== undefined) {
            const p = state.tasks.find((t) => matchRef(t, cmd.args.parent!))
            if (p && p.id !== task.id) {
              task.parent_id = p.id
            }
          }
          if (cmd.args.lane) {
            task.lane = cmd.args.lane
          }
          if (cmd.args.board) {
            task.board = cmd.args.board
            task.boards = [cmd.args.board]
          }
          if (cmd.args.add_board && !task.boards.includes(cmd.args.add_board)) {
            task.boards = [...task.boards, cmd.args.add_board]
            task.board ??= cmd.args.add_board
          }
          if (cmd.args.remove_board) {
            task.boards = task.boards.filter((b) => b !== cmd.args.remove_board)
            task.board = task.boards[0] ?? null
          }
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_reorder": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          pushUndo(`reorder #${task.short_id}`)
          const siblings = state.tasks
            .filter(
              (t) =>
                t.parent_id === task.parent_id &&
                t.lane === task.lane &&
                t.id !== task.id &&
                t.status === "pending"
            )
            .sort((a, b) => a.position - b.position)
          if (cmd.args.placement.kind === "top") {
            siblings.unshift(task)
          } else if (cmd.args.placement.kind === "bottom") {
            siblings.push(task)
          } else {
            const targetRef = cmd.args.placement.target
            const idx = siblings.findIndex((s) => matchRef(s, targetRef))
            const insertAt =
              idx === -1
                ? siblings.length
                : cmd.args.placement.kind === "before"
                ? idx
                : idx + 1
            siblings.splice(insertAt, 0, task)
          }
          siblings.forEach((s, i) => {
            s.position = i
          })
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_set_hidden": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          task.hidden = cmd.args.hidden
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "task_set_epic": {
          const task = state.tasks.find((t) => matchRef(t, cmd.args.id))
          if (!task) {
            return yield* new RpcError({ code: "not_found", message: "task not found" })
          }
          task.is_epic = cmd.args.is_epic
          const seq = yield* emitStateChanged()
          return { op: "task_updated", data: { task: structuredClone(task), seq } }
        }
        case "board_create": {
          const name = cmd.args.name.trim()
          if (!name) {
            return yield* new RpcError({ code: "invalid_input", message: "board name is empty" })
          }
          let board = state.boards.find((b) => b.name === name)
          if (!board) {
            board = { id: uuid(900 + state.boards.length + 1), name }
            state.boards.push(board)
          }
          if (cmd.args.activate) {
            state.activeBoard = name
          }
          const seq = yield* emitStateChanged()
          return {
            op: "board_updated",
            data: {
              board: {
                id: board.id,
                name: board.name,
                is_active: state.activeBoard === board.name,
                pending_count: state.tasks.filter(
                  (t) => t.status === "pending" && t.boards.includes(board!.name)
                ).length,
              },
              seq,
            },
          }
        }
        case "board_use": {
          state.activeBoard = cmd.args.name
          const board = cmd.args.name
            ? state.boards.find((b) => b.name === cmd.args.name)
            : undefined
          const seq = yield* emitStateChanged()
          return {
            op: "board_updated",
            data: {
              board: board
                ? {
                    id: board.id,
                    name: board.name,
                    is_active: true,
                    pending_count: state.tasks.filter(
                      (t) => t.status === "pending" && t.boards.includes(board.name)
                    ).length,
                  }
                : null,
              seq,
            },
          }
        }
        case "focus_start": {
          const now = Date.now()
          const durationMs = parseDurationMs(cmd.args.duration)
          state.focus = {
            id: uuid(700 + state.seq),
            name: cmd.args.name?.trim() || "Deep work",
            started_at: new Date(now).toISOString(),
            ends_at: new Date(now + durationMs).toISOString(),
          }
          const seq = yield* emitStateChanged()
          return { op: "focus_updated", data: { focus: structuredClone(state.focus), seq } }
        }
        case "focus_extend": {
          if (!state.focus) {
            return yield* new RpcError({ code: "not_found", message: "no active focus session" })
          }
          const extra = parseDurationMs(cmd.args.duration)
          state.focus = {
            ...state.focus,
            ends_at: new Date(Date.parse(state.focus.ends_at) + extra).toISOString(),
          }
          const seq = yield* emitStateChanged()
          return { op: "focus_updated", data: { focus: structuredClone(state.focus), seq } }
        }
        case "focus_stop": {
          const ended = state.focus
          state.focus = null
          const seq = yield* emitStateChanged()
          if (ended) {
            yield* PubSub.publish(pubsub, { event: "focus_ended", data: { focus: ended } })
          }
          return { op: "focus_updated", data: { focus: null, seq } }
        }
        case "timer_start": {
          const shortId = state.nextAlarmShortId++
          const ms = parseDurationMs(cmd.args.duration)
          const alarm: AlarmView = {
            id: uuid(500 + shortId),
            short_id: shortId,
            kind: "timer",
            task_id: null,
            label: cmd.args.label?.trim() || `Timer ${cmd.args.duration}`,
            fires_at: new Date(Date.now() + ms).toISOString(),
            remaining_ms: null,
            status: "armed",
            sound: cmd.args.sound ?? "chime",
            on_fire: cmd.args.on_fire ?? null,
          }
          state.alarms.push(alarm)
          const seq = yield* emitStateChanged()
          return { op: "alarm_updated", data: { alarm: structuredClone(alarm), seq } }
        }
        case "alarm_create": {
          const shortId = state.nextAlarmShortId++
          const alarm: AlarmView = {
            id: uuid(500 + shortId),
            short_id: shortId,
            kind: "alarm",
            task_id: null,
            label: cmd.args.label?.trim() || `Alarm ${cmd.args.at}`,
            fires_at: parseDueIso(cmd.args.at) ?? new Date(Date.now() + 3_600_000).toISOString(),
            remaining_ms: null,
            status: "armed",
            sound: cmd.args.sound ?? "chime",
            recurrence: cmd.args.repeat,
            on_fire: cmd.args.on_fire ?? null,
          }
          state.alarms.push(alarm)
          const seq = yield* emitStateChanged()
          return { op: "alarm_updated", data: { alarm: structuredClone(alarm), seq } }
        }
        case "alarm_action": {
          const alarm = state.alarms.find((a) => matchAlarmRef(a, cmd.args.id))
          if (!alarm) {
            return yield* new RpcError({ code: "not_found", message: "alarm not found" })
          }
          switch (cmd.args.action.kind) {
            case "dismiss":
              alarm.status = "dismissed"
              alarm.fires_at = null
              break
            case "pause":
              alarm.remaining_ms = alarm.fires_at
                ? Math.max(1_000, Date.parse(alarm.fires_at) - Date.now())
                : 60_000
              alarm.fires_at = null
              alarm.status = "paused"
              break
            case "resume":
              alarm.fires_at = new Date(Date.now() + (alarm.remaining_ms ?? 60_000)).toISOString()
              alarm.remaining_ms = null
              alarm.status = "armed"
              break
            case "snooze":
              alarm.fires_at = new Date(
                Date.now() + parseDurationMs(cmd.args.action.duration)
              ).toISOString()
              alarm.status = "armed"
              break
          }
          const seq = yield* emitStateChanged()
          return { op: "alarm_updated", data: { alarm: structuredClone(alarm), seq } }
        }
        case "undo": {
          const entry = state.undoStack.pop()
          if (!entry) {
            return yield* new RpcError({ code: "not_found", message: "nothing to undo" })
          }
          state.redoStack.push({ description: entry.description, tasks: structuredClone(state.tasks) })
          state.tasks = entry.tasks
          const seq = yield* emitStateChanged()
          return { op: "undone", data: { description: entry.description, seq } }
        }
        case "redo": {
          const entry = state.redoStack.pop()
          if (!entry) {
            return yield* new RpcError({ code: "not_found", message: "nothing to redo" })
          }
          state.undoStack.push({ description: entry.description, tasks: structuredClone(state.tasks) })
          state.tasks = entry.tasks
          const seq = yield* emitStateChanged()
          return { op: "redone", data: { description: entry.description, seq } }
        }
        case "config_set": {
          state.config = state.config.filter((c) => c.key !== cmd.args.key)
          if (cmd.args.value !== null) {
            state.config.push({ key: cmd.args.key, value: cmd.args.value })
          }
          const seq = yield* emitStateChanged()
          return {
            op: "config_updated",
            data: { key: cmd.args.key, value: cmd.args.value, seq },
          }
        }
        case "typo_set":
        case "typo_remove": {
          const seq = yield* emitStateChanged()
          return { op: "typo_updated", data: { seq } }
        }
      }
    })

    const query = Effect.fn("MockTransport.query")(function* (
      q: Query
    ): Effect.fn.Return<QueryResult, TodoClientError> {
      recomputeEpicCounters()
      switch (q.op) {
        case "ping":
          return { op: "pong", data: { protocol_version: PROTOCOL_VERSION } }
        case "status_summary":
          return { op: "status_summary", data: buildSummary() }
        case "task_list": {
          const boardFilter = q.args.all_boards ? null : (q.args.board ?? state.activeBoard)
          const filtered = state.tasks.filter((t) => {
            if (t.status === "removed") return false
            if (!q.args.include_completed && t.status === "completed") return false
            if (!q.args.include_hidden && t.hidden) return false
            if (boardFilter !== null && !t.boards.includes(boardFilter)) return false
            return true
          })
          return {
            op: "task_list",
            data: {
              tasks: structuredClone(filtered).sort((a, b) => a.position - b.position),
              active_board: state.activeBoard,
            },
          }
        }
        case "task_search": {
          const needle = q.args.query.trim().toLowerCase()
          const nowMs = Date.now()
          const tasks = state.tasks.filter((t) => {
            if (!q.args.include_archive && t.status !== "pending") return false
            if (needle && !t.text.toLowerCase().includes(needle)) return false
            if (q.args.overdue && !(t.due_at && Date.parse(t.due_at) < nowMs)) return false
            if (q.args.upcoming && !(t.due_at && Date.parse(t.due_at) >= nowMs)) return false
            return true
          })
          return {
            op: "task_list",
            data: { tasks: structuredClone(tasks), active_board: state.activeBoard },
          }
        }
        case "archive_list": {
          const wantDone = q.args.done || !q.args.removed
          const wantRemoved = q.args.removed || !q.args.done
          const tasks = state.tasks.filter(
            (t) =>
              (wantDone && t.status === "completed") ||
              (wantRemoved && t.status === "removed")
          )
          return {
            op: "task_list",
            data: {
              tasks: structuredClone(tasks.slice(0, q.args.limit ?? 100)),
              active_board: state.activeBoard,
            },
          }
        }
        case "board_list": {
          const boards: Array<BoardView> = state.boards.map((b) => ({
            id: b.id,
            name: b.name,
            is_active: state.activeBoard === b.name,
            pending_count: state.tasks.filter(
              (t) => t.status === "pending" && t.boards.includes(b.name)
            ).length,
          }))
          return { op: "board_list", data: { boards } }
        }
        case "alarms_list": {
          const alarms = state.alarms.filter(
            (a) => q.args.include_dismissed || a.status !== "dismissed"
          )
          return { op: "alarms_list", data: { alarms: structuredClone(alarms) } }
        }
        case "config_list":
          return { op: "config_list", data: { entries: structuredClone(state.config) } }
        case "typo_list":
          return { op: "typo_list", data: { entries: [] } }
        case "daemon_info":
          return {
            op: "daemon_info",
            data: {
              protocol_version: PROTOCOL_VERSION,
              pid: 0,
              db_path: ":memory: (mock mode)",
              socket_path: "in-memory Effect PubSub",
              http_url: "mock://local",
              uptime_secs: Math.floor(performance.now() / 1000),
              seq: state.seq,
              next_wakeup_at: buildSummary().next_alarm?.fires_at ?? null,
            },
          }
      }
    })

    const events = Stream.fromPubSub(pubsub)

    return TodoTransport.of({
      mode: "mock",
      command,
      query,
      events,
      health: Effect.succeed({ ok: true, protocol_version: PROTOCOL_VERSION }),
    })
  })
)
