import { Cause, Context, Effect, Layer, Predicate, Queue, Ref, Stream } from "effect"
import {
  PROTOCOL_VERSION,
  type Command,
  type CommandResult,
  type Event,
  type Query,
  type QueryResult,
  type RequestEnvelope,
  type ResponseEnvelope,
  type ServerMessage,
} from "../generated"
import {
  DaemonOffline,
  ProtocolError,
  RpcError,
  Unauthorized,
  type TodoClientError,
} from "./errors"

export interface TransportConfigValue {
  readonly baseUrl: string
  readonly token: string
}

export class TransportConfig extends Context.Service<TransportConfig, TransportConfigValue>()(
  "todo-v2/effect/TransportConfig"
) {}

export interface DaemonHealth {
  readonly ok: boolean
  readonly protocol_version: number
}

export interface TodoTransportService {
  readonly mode: "daemon" | "mock"
  readonly command: (cmd: Command) => Effect.Effect<CommandResult, TodoClientError>
  readonly query: (query: Query) => Effect.Effect<QueryResult, TodoClientError>
  readonly events: Stream.Stream<Event, TodoClientError>
  readonly health: Effect.Effect<DaemonHealth, TodoClientError>
}

export class TodoTransport extends Context.Service<TodoTransport, TodoTransportService>()(
  "todo-v2/effect/TodoTransport"
) {
  static readonly httpWsLayer = Layer.effect(
    TodoTransport,
    Effect.gen(function* () {
      const config = yield* TransportConfig
      const nextId = yield* Ref.make(1)
      const normalizedBase = config.baseUrl.replace(/\/+$/, "")

      const allocateId = Ref.getAndUpdate(nextId, (id) => id + 1)

      const postRpc = Effect.fn("TodoTransport.postRpc")(function* (
        envelope: RequestEnvelope
      ): Effect.fn.Return<ResponseEnvelope, TodoClientError> {
        const rpcUrl = `${normalizedBase}/rpc`
        const response = yield* Effect.tryPromise({
          try: () =>
            fetch(rpcUrl, {
              method: "POST",
              headers: {
                "Content-Type": "application/json",
                Authorization: `Bearer ${config.token}`,
              },
              body: JSON.stringify(envelope),
            }),
          catch: (cause) =>
            new DaemonOffline({
              url: rpcUrl,
              message: cause instanceof Error ? cause.message : "network request failed",
              cause,
            }),
        })

        if (response.status === 401) {
          return yield* new Unauthorized({
            url: rpcUrl,
            message: "missing or invalid bearer token",
          })
        }

        const raw: unknown = yield* Effect.tryPromise({
          try: () => response.json(),
          catch: (cause) =>
            new ProtocolError({
              message: `invalid JSON from daemon (${response.status}): ${
                cause instanceof Error ? cause.message : String(cause)
              }`,
            }),
        })

        if (
          !Predicate.isObject(raw) ||
          !Predicate.isBoolean(raw.ok) ||
          !Predicate.isNumber(raw.id)
        ) {
          return yield* new ProtocolError({
            message: "response did not match ResponseEnvelope shape",
          })
        }

        const env = raw as unknown as ResponseEnvelope
        if (!env.ok) {
          return yield* new RpcError({
            code: env.error?.code ?? "unknown_error",
            message: env.error?.message ?? "command failed",
          })
        }
        return env
      })

      const command = Effect.fn("TodoTransport.command")(function* (
        cmd: Command
      ): Effect.fn.Return<CommandResult, TodoClientError> {
        const id = yield* allocateId
        const env = yield* postRpc({
          id,
          v: PROTOCOL_VERSION,
          kind: "command",
          payload: cmd,
        })
        if (env.result?.type !== "command") {
          return yield* new ProtocolError({
            message: "expected command response payload",
          })
        }
        return env.result.data
      })

      const query = Effect.fn("TodoTransport.query")(function* (
        q: Query
      ): Effect.fn.Return<QueryResult, TodoClientError> {
        const id = yield* allocateId
        const env = yield* postRpc({
          id,
          v: PROTOCOL_VERSION,
          kind: "query",
          payload: q,
        })
        if (env.result?.type !== "query") {
          return yield* new ProtocolError({
            message: "expected query response payload",
          })
        }
        return env.result.data
      })

      const health = Effect.gen(function* () {
        const url = `${normalizedBase}/health`
        const response = yield* Effect.tryPromise({
          try: () => fetch(url),
          catch: (cause) =>
            new DaemonOffline({
              url,
              message: cause instanceof Error ? cause.message : "network request failed",
              cause,
            }),
        })
        const raw: unknown = yield* Effect.tryPromise({
          try: () => response.json(),
          catch: () => new ProtocolError({ message: "invalid /health JSON payload" }),
        })
        if (
          !Predicate.isObject(raw) ||
          !Predicate.isBoolean(raw.ok) ||
          !Predicate.isNumber(raw.protocol_version)
        ) {
          return yield* new ProtocolError({ message: "unexpected /health payload shape" })
        }
        return {
          ok: raw.ok,
          protocol_version: raw.protocol_version,
        } satisfies DaemonHealth
      })

      const wsUrl = `${normalizedBase.replace(/^http/i, "ws")}/ws?token=${encodeURIComponent(
        config.token
      )}`

      const events: Stream.Stream<Event, TodoClientError> = Stream.callback<
        Event,
        TodoClientError
      >(
        Effect.fn(function* (queue) {
          const id = yield* allocateId
          yield* Effect.acquireRelease(
            Effect.sync(() => {
              const socket = new WebSocket(wsUrl)
              let opened = false

              socket.addEventListener("open", () => {
                opened = true
                const subscribeReq: RequestEnvelope = {
                  id,
                  v: PROTOCOL_VERSION,
                  kind: "subscribe",
                }
                socket.send(JSON.stringify(subscribeReq))
              })

              socket.addEventListener("message", (msgEvent) => {
                if (!Predicate.isString(msgEvent.data)) {
                  return
                }
                try {
                  const parsed = JSON.parse(msgEvent.data) as ServerMessage
                  if (parsed.kind === "event") {
                    Queue.offerUnsafe(queue, parsed.payload)
                  } else if (
                    parsed.kind === "response" &&
                    parsed.ok &&
                    parsed.result?.type === "subscribed"
                  ) {
                    const summary = parsed.result.data.summary
                    Queue.offerUnsafe(queue, {
                      event: "state_changed",
                      data: { seq: summary.seq, summary },
                    })
                  }
                } catch {
                  // Ignore malformed non-protocol frames without dropping socket.
                }
              })

              socket.addEventListener("error", (ev) => {
                Queue.failCauseUnsafe(
                  queue,
                  Cause.fail(
                    new DaemonOffline({
                      url: wsUrl,
                      message: opened ? "websocket stream interrupted" : "websocket failed to connect",
                      cause: ev,
                    })
                  )
                )
              })

              socket.addEventListener("close", (ev) => {
                if (ev.code === 1000) {
                  Queue.endUnsafe(queue)
                  return
                }
                Queue.failCauseUnsafe(
                  queue,
                  Cause.fail(
                    new DaemonOffline({
                      url: wsUrl,
                      message: `websocket closed (${ev.code}${ev.reason ? `: ${ev.reason}` : ""})`,
                      cause: ev,
                    })
                  )
                )
              })

              return socket
            }),
            (socket) =>
              Effect.sync(() => {
                if (
                  socket.readyState === WebSocket.OPEN ||
                  socket.readyState === WebSocket.CONNECTING
                ) {
                  socket.close(1000, "client unsubscribed")
                }
              })
          )
        })
      )

      return TodoTransport.of({
        mode: "daemon",
        command,
        query,
        events,
        health,
      })
    })
  )
}
