import {
  Context,
  Effect,
  Fiber,
  Layer,
  ManagedRuntime,
  Schedule,
  Stream,
  SubscriptionRef,
} from "effect"
import type {
  AlarmView,
  BoardView,
  Command,
  CommandResult,
  ConfigEntry,
  DaemonInfo,
  Event,
  StatusSummary,
  TaskView,
} from "../generated"
import { formatClientError, type TodoClientError } from "./errors"
import { MockTransportLive } from "./mockTransport"
import { TodoTransport, TransportConfig, type TransportConfigValue } from "./transport"

export type ConnectionState =
  | "connecting"
  | "live"
  | "reconnecting"
  | "unauthorized"
  | "offline"

export type ActiveView = "board" | "timers" | "archive" | "settings"

export interface ToastNotice {
  readonly id: number
  readonly message: string
  readonly tone: "info" | "error" | "alarm"
}

export interface AppSnapshot {
  readonly connection: ConnectionState
  readonly mode: "daemon" | "mock"
  readonly lastError: string | null
  readonly summary: StatusSummary | null
  readonly tasks: ReadonlyArray<TaskView>
  readonly boards: ReadonlyArray<BoardView>
  readonly alarms: ReadonlyArray<AlarmView>
  readonly archive: ReadonlyArray<TaskView>
  readonly config: ReadonlyArray<ConfigEntry>
  readonly daemonInfo: DaemonInfo | null
  readonly activeView: ActiveView
  readonly includeCompleted: boolean
  readonly includeHidden: boolean
  readonly allBoards: boolean
  readonly toast: ToastNotice | null
}

const initialSnapshot = (mode: "daemon" | "mock"): AppSnapshot => ({
  connection: "connecting",
  mode,
  lastError: null,
  summary: null,
  tasks: [],
  boards: [],
  alarms: [],
  archive: [],
  config: [],
  daemonInfo: null,
  activeView: "board",
  includeCompleted: false,
  includeHidden: false,
  allBoards: false,
  toast: null,
})

export interface TodoStoreService {
  readonly ref: SubscriptionRef.SubscriptionRef<AppSnapshot>
  readonly refresh: Effect.Effect<void>
  readonly dispatch: (
    cmd: Command,
    successToast?: string
  ) => Effect.Effect<CommandResult | null>
  readonly search: (
    query: string,
    opts?: { includeArchive?: boolean; overdue?: boolean; upcoming?: boolean }
  ) => Effect.Effect<ReadonlyArray<TaskView>, TodoClientError>
  readonly loadArchive: (opts?: {
    done?: boolean
    removed?: boolean
    limit?: number
  }) => Effect.Effect<void>
  readonly setView: (view: ActiveView) => Effect.Effect<void>
  readonly setFilters: (patch: {
    includeCompleted?: boolean
    includeHidden?: boolean
    allBoards?: boolean
  }) => Effect.Effect<void>
  readonly clearToast: Effect.Effect<void>
}

export class TodoStore extends Context.Service<TodoStore, TodoStoreService>()(
  "todo-v2/effect/TodoStore"
) {
  static readonly layer = Layer.effect(
    TodoStore,
    Effect.gen(function* () {
      const transport = yield* TodoTransport
      const ref = yield* SubscriptionRef.make<AppSnapshot>(initialSnapshot(transport.mode))
      let toastSeq = 0

      const pushToast = (message: string, tone: ToastNotice["tone"]) =>
        SubscriptionRef.update(ref, (s) => ({
          ...s,
          toast: { id: ++toastSeq, message, tone },
        }))

      const handleError = (error: TodoClientError): Effect.Effect<void> => {
        const message = formatClientError(error)
        return SubscriptionRef.update(ref, (s): AppSnapshot => ({
          ...s,
          connection:
            error._tag === "Unauthorized"
              ? "unauthorized"
              : error._tag === "DaemonOffline"
              ? "offline"
              : s.connection,
          lastError: message,
          toast: { id: ++toastSeq, message, tone: "error" },
        }))
      }

      const refresh: Effect.Effect<void> = Effect.gen(function* () {
        const current = yield* SubscriptionRef.get(ref)
        const [summaryRes, tasksRes, boardsRes, alarmsRes, configRes, infoRes] = yield* Effect.all(
          [
            transport.query({ op: "status_summary" }),
            transport.query({
              op: "task_list",
              args: {
                include_completed: current.includeCompleted,
                include_hidden: current.includeHidden,
                all_boards: current.allBoards,
              },
            }),
            transport.query({ op: "board_list" }),
            transport.query({ op: "alarms_list", args: { include_dismissed: false } }),
            transport.query({ op: "config_list" }),
            transport.query({ op: "daemon_info" }),
          ],
          { concurrency: "unbounded" }
        )

        yield* SubscriptionRef.update(ref, (s): AppSnapshot => ({
          ...s,
          connection: "live",
          lastError: null,
          summary: summaryRes.op === "status_summary" ? summaryRes.data : s.summary,
          tasks: tasksRes.op === "task_list" ? tasksRes.data.tasks : s.tasks,
          boards: boardsRes.op === "board_list" ? boardsRes.data.boards : s.boards,
          alarms: alarmsRes.op === "alarms_list" ? alarmsRes.data.alarms : s.alarms,
          config: configRes.op === "config_list" ? configRes.data.entries : s.config,
          daemonInfo: infoRes.op === "daemon_info" ? infoRes.data : s.daemonInfo,
        }))
      }).pipe(Effect.catch(handleError))

      const loadArchive = Effect.fn("TodoStore.loadArchive")(function* (opts?: {
        done?: boolean
        removed?: boolean
        limit?: number
      }) {
        const res = yield* transport.query({
          op: "archive_list",
          args: {
            done: opts?.done ?? false,
            removed: opts?.removed ?? false,
            limit: opts?.limit ?? 100,
          },
        })
        if (res.op === "task_list") {
          yield* SubscriptionRef.update(ref, (s): AppSnapshot => ({ ...s, archive: res.data.tasks }))
        }
      }, Effect.catch(handleError))

      const dispatch = Effect.fn("TodoStore.dispatch")(function* (
        cmd: Command,
        successToast?: string
      ): Effect.fn.Return<CommandResult | null> {
        const result = yield* transport.command(cmd).pipe(
          Effect.map((r): CommandResult | null => r),
          Effect.catch((error) => handleError(error).pipe(Effect.as(null)))
        )
        if (result !== null) {
          yield* refresh
          const current = yield* SubscriptionRef.get(ref)
          if (current.activeView === "archive") {
            yield* loadArchive()
          }
          if (successToast) {
            yield* pushToast(successToast, "info")
          }
        }
        return result
      })

      const search = Effect.fn("TodoStore.search")(function* (
        query: string,
        opts?: { includeArchive?: boolean; overdue?: boolean; upcoming?: boolean }
      ): Effect.fn.Return<ReadonlyArray<TaskView>, TodoClientError> {
        const res = yield* transport.query({
          op: "task_search",
          args: {
            query,
            include_archive: opts?.includeArchive ?? false,
            overdue: opts?.overdue ?? false,
            upcoming: opts?.upcoming ?? false,
          },
        })
        return res.op === "task_list" ? res.data.tasks : []
      })

      const setView = Effect.fn("TodoStore.setView")(function* (view: ActiveView) {
        yield* SubscriptionRef.update(ref, (s): AppSnapshot => ({ ...s, activeView: view }))
        if (view === "archive") {
          yield* loadArchive()
        }
      })

      const setFilters = Effect.fn("TodoStore.setFilters")(function* (patch: {
        includeCompleted?: boolean
        includeHidden?: boolean
        allBoards?: boolean
      }) {
        yield* SubscriptionRef.update(ref, (s): AppSnapshot => ({
          ...s,
          includeCompleted: patch.includeCompleted ?? s.includeCompleted,
          includeHidden: patch.includeHidden ?? s.includeHidden,
          allBoards: patch.allBoards ?? s.allBoards,
        }))
        yield* refresh
      })

      const clearToast = SubscriptionRef.update(ref, (s): AppSnapshot => ({ ...s, toast: null }))

      const handleLiveEvent = Effect.fn("TodoStore.handleLiveEvent")(function* (event: Event) {
        switch (event.event) {
          case "state_changed":
            yield* SubscriptionRef.update(ref, (s): AppSnapshot => ({
              ...s,
              connection: "live",
              lastError: null,
              summary: event.data.summary,
            }))
            yield* refresh
            break
          case "alarm_ringing":
            yield* pushToast(`Alarm ringing: ${event.data.alarm.label}`, "alarm")
            yield* refresh
            break
          case "focus_ended":
            yield* pushToast(`Focus session finished: ${event.data.focus.name}`, "alarm")
            yield* refresh
            break
        }
      })

      // Exponential backoff with jitter for WebSocket reconnects.
      const reconnectSchedule = Schedule.min([
        Schedule.exponential("400 millis"),
        Schedule.spaced("8 seconds"),
      ]).pipe(Schedule.jittered)

      const liveStream = transport.events.pipe(
        Stream.tap(handleLiveEvent),
        Stream.catch((err) =>
          Stream.fromEffect(
            SubscriptionRef.update(ref, (s): AppSnapshot => ({
              ...s,
              connection: err._tag === "Unauthorized" ? "unauthorized" : "reconnecting",
              lastError: formatClientError(err),
            }))
          ).pipe(Stream.flatMap(() => Stream.fail(err)))
        ),
        Stream.retry(
          reconnectSchedule.pipe(
            Schedule.setInputType<TodoClientError>(),
            Schedule.while(({ input }) => input._tag !== "Unauthorized")
          )
        )
      )

      // Initial hydration + scoped background live event subscriber.
      yield* refresh
      yield* Effect.forkScoped(Stream.runDrain(liveStream).pipe(Effect.ignore))

      return TodoStore.of({
        ref,
        refresh,
        dispatch,
        search,
        loadArchive,
        setView,
        setFilters,
        clearToast,
      })
    })
  )
}

export type RuntimeOptions =
  | { readonly mode: "mock" }
  | { readonly mode: "daemon"; readonly config: TransportConfigValue }

export interface TodoController {
  readonly getSnapshot: () => AppSnapshot
  readonly subscribe: (listener: () => void) => () => void
  readonly refresh: () => Promise<void>
  readonly dispatch: (cmd: Command, successToast?: string) => Promise<CommandResult | null>
  readonly search: (
    query: string,
    opts?: { includeArchive?: boolean; overdue?: boolean; upcoming?: boolean }
  ) => Promise<ReadonlyArray<TaskView>>
  readonly loadArchive: (opts?: {
    done?: boolean
    removed?: boolean
    limit?: number
  }) => Promise<void>
  readonly setView: (view: ActiveView) => Promise<void>
  readonly setFilters: (patch: {
    includeCompleted?: boolean
    includeHidden?: boolean
    allBoards?: boolean
  }) => Promise<void>
  readonly clearToast: () => Promise<void>
  readonly dispose: () => Promise<void>
}

export const createTodoController = (options: RuntimeOptions): TodoController => {
  const transportLayer =
    options.mode === "mock"
      ? MockTransportLive
      : TodoTransport.httpWsLayer.pipe(
          Layer.provide(Layer.succeed(TransportConfig, options.config))
        )

  const appLayer = TodoStore.layer.pipe(Layer.provide(transportLayer))
  const runtime = ManagedRuntime.make(appLayer)

  let latestSnapshot: AppSnapshot = initialSnapshot(options.mode)
  const listeners = new Set<() => void>()
  let watcherFiber: Fiber.Fiber<void, never> | null = null

  const notify = () => {
    for (const listener of listeners) {
      listener()
    }
  }

  // Boot the store and subscribe to SubscriptionRef changes for React useSyncExternalStore.
  const bootProgram = TodoStore.use((store) =>
    Effect.gen(function* () {
      latestSnapshot = yield* SubscriptionRef.get(store.ref)
      notify()
      yield* Stream.runForEach(SubscriptionRef.changes(store.ref), (snap) =>
        Effect.sync(() => {
          latestSnapshot = snap
          notify()
        })
      )
    })
  )

  watcherFiber = runtime.runFork(bootProgram)

  return {
    getSnapshot: () => latestSnapshot,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    refresh: () => runtime.runPromise(TodoStore.use((s) => s.refresh)),
    dispatch: (cmd, successToast) =>
      runtime.runPromise(TodoStore.use((s) => s.dispatch(cmd, successToast))),
    search: (query, opts) =>
      runtime.runPromise(
        TodoStore.use((s) => s.search(query, opts)).pipe(
          Effect.catch(() => Effect.succeed([] as ReadonlyArray<TaskView>))
        )
      ),
    loadArchive: (opts) => runtime.runPromise(TodoStore.use((s) => s.loadArchive(opts))),
    setView: (view) => runtime.runPromise(TodoStore.use((s) => s.setView(view))),
    setFilters: (patch) => runtime.runPromise(TodoStore.use((s) => s.setFilters(patch))),
    clearToast: () => runtime.runPromise(TodoStore.use((s) => s.clearToast)),
    dispose: async () => {
      listeners.clear()
      if (watcherFiber) {
        await runtime.runPromise(Fiber.interrupt(watcherFiber)).catch(() => undefined)
      }
      await runtime.dispose()
    },
  }
}
