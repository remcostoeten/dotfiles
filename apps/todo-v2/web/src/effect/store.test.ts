import { Effect, Layer, SubscriptionRef } from "effect"
import { describe, expect, it } from "vitest"
import { MockTransportLive } from "./mockTransport"
import { createTodoController, TodoStore } from "./store"

const TestLayer = TodoStore.layer.pipe(Layer.provide(MockTransportLive))

describe("TodoStore (Effect-TS 4.2)", () => {
  it("hydrates tasks, boards, alarms and handles task lifecycle + undo/redo", async () => {
    await Effect.runPromise(
      Effect.scoped(
        Effect.gen(function* () {
          const store = yield* TodoStore
          const initial = yield* SubscriptionRef.get(store.ref)
          expect(initial.connection).toBe("live")
          expect(initial.boards.length).toBeGreaterThanOrEqual(2)
          expect(initial.tasks.length).toBeGreaterThan(0)

          const created = yield* store.dispatch({
            op: "task_create",
            args: {
              text: "Verify Effect v4 store",
              is_epic: false,
              priority: "high",
              lane: "now",
              off_board: false,
            },
          })
          expect(created?.op).toBe("task_created")

          const afterCreate = yield* SubscriptionRef.get(store.ref)
          const createdTask = afterCreate.tasks.find((t) => t.text === "Verify Effect v4 store")
          expect(createdTask).toBeDefined()

          yield* store.dispatch({
            op: "task_complete",
            args: { id: createdTask!.id },
          })
          yield* store.loadArchive({ done: true })
          const afterDone = yield* SubscriptionRef.get(store.ref)
          expect(afterDone.archive.some((t) => t.id === createdTask!.id)).toBe(true)

          yield* store.dispatch({ op: "undo" })
          const afterUndo = yield* SubscriptionRef.get(store.ref)
          expect(afterUndo.tasks.some((t) => t.id === createdTask!.id)).toBe(true)

          const hits = yield* store.search("Effect v4")
          expect(hits.length).toBe(1)
        }).pipe(Effect.provide(TestLayer))
      )
    )
  })

  it("manages focus sessions, timers, and surfaces typed RpcError gracefully", async () => {
    const controller = createTodoController({ mode: "mock" })
    try {
      await controller.refresh()
      await controller.dispatch({
        op: "focus_start",
        args: { duration: "25m", name: "Ship #29", group_epic: false },
      })
      expect(controller.getSnapshot().summary?.active_focus?.name).toBe("Ship #29")

      await controller.dispatch({
        op: "timer_start",
        args: { duration: "10m", label: "Coffee" },
      })
      expect(controller.getSnapshot().alarms.some((a) => a.label === "Coffee")).toBe(true)

      // Trigger typed RpcError (missing task id) — should populate error toast, not throw.
      const res = await controller.dispatch({
        op: "task_complete",
        args: { id: 999999 },
      })
      expect(res).toBeNull()
      expect(controller.getSnapshot().toast?.tone).toBe("error")
    } finally {
      await controller.dispose()
    }
  })
})
