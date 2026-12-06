import { createContext, useContext, useSyncExternalStore } from "react"
import { createTodoController, type AppSnapshot, type TodoController } from "./store"

export interface SavedConnection {
  readonly mode: "daemon" | "mock"
  readonly baseUrl: string
  readonly token: string
}

const STORAGE_KEY = "todo-v2.connection.v1"

interface TauriInternals {
  invoke?: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>
}

interface DiscoveredDaemon {
  readonly base_url: string
  readonly token: string
}

export const isTauriDesktop = (): boolean =>
  typeof window !== "undefined" &&
  "__TAURI_INTERNALS__" in window &&
  typeof (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__
    ?.invoke === "function"

export const loadSavedConnection = (): SavedConnection | null => {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (!raw) return null
    const parsed = JSON.parse(raw) as Partial<SavedConnection>
    if (parsed.mode === "mock") {
      return {
        mode: "mock",
        baseUrl: parsed.baseUrl ?? "http://127.0.0.1:4193",
        token: parsed.token ?? "",
      }
    }
    if (parsed.mode === "daemon" && parsed.baseUrl && parsed.token) {
      return {
        mode: "daemon",
        baseUrl: parsed.baseUrl,
        token: parsed.token,
      }
    }
  } catch {
    // Ignore corrupt localStorage entries.
  }
  return null
}

export const saveConnection = (conn: SavedConnection): void => {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(conn))
  } catch {
    // Ignore quota / privacy mode failures.
  }
}

export const discoverInitialConnection = async (): Promise<SavedConnection> => {
  // 1. Explicit URL query params (?url=...&token=...) for quick sharing / self-hosting.
  const params = new URLSearchParams(window.location.search)
  const qUrl = params.get("url")
  const qToken = params.get("token")
  if (qToken) {
    const conn: SavedConnection = {
      mode: "daemon",
      baseUrl: qUrl || window.location.origin,
      token: qToken,
    }
    saveConnection(conn)
    try {
      params.delete("token")
      params.delete("url")
      const qs = params.toString()
      const cleanUrl = `${window.location.pathname}${qs ? `?${qs}` : ""}${window.location.hash}`
      window.history.replaceState({}, "", cleanUrl)
    } catch {
      // Ignore restricted history environments.
    }
    return conn
  }

  // 2. Tauri desktop auto-discovery via Rust command reading todo_ipc::data_dir().
  if (isTauriDesktop()) {
    try {
      const invoke = (window as unknown as { __TAURI_INTERNALS__: TauriInternals })
        .__TAURI_INTERNALS__.invoke!
      const found = await invoke<DiscoveredDaemon | null>("discover_daemon")
      if (found && found.base_url && found.token) {
        const conn: SavedConnection = {
          mode: "daemon",
          baseUrl: found.base_url,
          token: found.token,
        }
        saveConnection(conn)
        return conn
      }
    } catch {
      // Fall back to saved connection or demo mode.
    }
  }

  // 3. Previously saved user preference.
  const saved = loadSavedConnection()
  if (saved) {
    return saved
  }

  // 4. Default to instant offline Demo / Mock mode until user connects todod.
  return {
    mode: "mock",
    baseUrl: "http://127.0.0.1:4193",
    token: "",
  }
}

export const createControllerFromConnection = (conn: SavedConnection): TodoController =>
  conn.mode === "daemon" && conn.token.trim().length > 0
    ? createTodoController({
        mode: "daemon",
        config: { baseUrl: conn.baseUrl.trim(), token: conn.token.trim() },
      })
    : createTodoController({ mode: "mock" })

export interface TodoContextValue {
  readonly controller: TodoController
  readonly connection: SavedConnection
  readonly applyConnection: (next: SavedConnection) => void
  readonly theme: "obsidian" | "paper"
  readonly setTheme: (theme: "obsidian" | "paper") => void
}

export const TodoContext = createContext<TodoContextValue | null>(null)

export const useTodoContext = (): TodoContextValue => {
  const ctx = useContext(TodoContext)
  if (!ctx) {
    throw new Error("useTodoContext must be used inside TodoProvider")
  }
  return ctx
}

export const useTodoSnapshot = (): AppSnapshot => {
  const { controller } = useTodoContext()
  return useSyncExternalStore(controller.subscribe, controller.getSnapshot)
}
