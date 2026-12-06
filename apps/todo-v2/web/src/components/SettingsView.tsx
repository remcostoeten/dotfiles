import { useState, type FormEvent } from "react"
import { Moon, Plug, RefreshCw, Server, Sun, Trash2 } from "lucide-react"
import {
  isTauriDesktop,
  useTodoContext,
  useTodoSnapshot,
  type SavedConnection,
} from "../effect/bootstrap"
import { formatUptime } from "../utils/time"

export function SettingsView() {
  const { controller, connection, applyConnection, theme, setTheme } = useTodoContext()
  const snap = useTodoSnapshot()

  const [mode, setMode] = useState<"daemon" | "mock">(connection.mode)
  const [baseUrl, setBaseUrl] = useState(connection.baseUrl)
  const [token, setToken] = useState(connection.token)

  const [cfgKey, setCfgKey] = useState("")
  const [cfgVal, setCfgVal] = useState("")

  const handleSaveConnection = (e: FormEvent) => {
    e.preventDefault()
    const next: SavedConnection = {
      mode,
      baseUrl: baseUrl.trim() || "http://127.0.0.1:4193",
      token: token.trim(),
    }
    applyConnection(next)
  }

  const handleSetConfig = async (e: FormEvent) => {
    e.preventDefault()
    if (!cfgKey.trim()) return
    await controller.dispatch(
      {
        op: "config_set",
        args: { key: cfgKey.trim(), value: cfgVal.trim() || null },
      },
      `Saved config "${cfgKey.trim()}"`
    )
    setCfgKey("")
    setCfgVal("")
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 18 }}>
      <div className="view-header" style={{ marginBottom: 0 }}>
        <div>
          <h1 className="view-title">Settings & Connection</h1>
          <div className="view-subtitle">
            {isTauriDesktop()
              ? "Running inside Tauri v2 native desktop shell"
              : "Running in standalone Web mode — identical protocol to CLI & System Tray"}
          </div>
        </div>
      </div>

      <div className="two-col">
        <section className="card">
          <div className="between">
            <div className="row">
              <Plug size={16} />
              <strong>Daemon transport (Effect-TS)</strong>
            </div>
            <span
              className={`badge ${
                snap.connection === "live"
                  ? "ok"
                  : snap.connection === "unauthorized" || snap.connection === "offline"
                  ? "danger"
                  : "warn"
              }`}
            >
              {snap.mode === "mock" ? "demo / mock" : snap.connection}
            </span>
          </div>

          <form onSubmit={handleSaveConnection} style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div className="row">
              <button
                type="button"
                className={`chip-toggle ${mode === "daemon" ? "active" : ""}`}
                onClick={() => setMode("daemon")}
              >
                Live todod (HTTP + WS)
              </button>
              <button
                type="button"
                className={`chip-toggle ${mode === "mock" ? "active" : ""}`}
                onClick={() => setMode("mock")}
              >
                In-memory Demo mode
              </button>
            </div>

            {mode === "daemon" && (
              <>
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <label className="field-label" htmlFor="daemon-url">
                    Daemon HTTP URL
                  </label>
                  <input
                    id="daemon-url"
                    className="input mono"
                    placeholder="http://127.0.0.1:4193"
                    value={baseUrl}
                    onChange={(e) => setBaseUrl(e.target.value)}
                  />
                </div>

                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  <label className="field-label" htmlFor="daemon-token">
                    Bearer Token
                  </label>
                  <input
                    id="daemon-token"
                    type="password"
                    className="input mono"
                    placeholder="Contents of ~/.local/share/todo-v2/http.token"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                  />
                </div>

                <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                  Start the daemon with{" "}
                  <code className="mono">todod --http</code> (binds{" "}
                  <code className="mono">127.0.0.1:4193</code> and generates a local bearer token).
                </div>
              </>
            )}

            <div className="row">
              <button type="submit" className="btn btn-primary btn-sm">
                Apply & reconnect
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void controller.refresh()}
              >
                <RefreshCw size={13} /> Refresh now
              </button>
            </div>
          </form>
        </section>

        <section className="card">
          <div className="row">
            {theme === "obsidian" ? <Moon size={16} /> : <Sun size={16} />}
            <strong>Appearance</strong>
          </div>
          <div className="row">
            <button
              type="button"
              className={`chip-toggle ${theme === "obsidian" ? "active" : ""}`}
              onClick={() => setTheme("obsidian")}
            >
              <Moon size={13} /> Obsidian Dark
            </button>
            <button
              type="button"
              className={`chip-toggle ${theme === "paper" ? "active" : ""}`}
              onClick={() => setTheme("paper")}
            >
              <Sun size={13} /> Paper Light
            </button>
          </div>

          <div style={{ marginTop: 8, paddingTop: 12, borderTop: "1px solid var(--border-subtle)" }}>
            <div className="row" style={{ marginBottom: 8 }}>
              <Server size={15} />
              <strong>Daemon info</strong>
            </div>
            {snap.daemonInfo ? (
              <div
                className="mono"
                style={{
                  fontSize: 12,
                  color: "var(--text-secondary)",
                  display: "grid",
                  gridTemplateColumns: "110px 1fr",
                  gap: "4px 10px",
                }}
              >
                <span>protocol</span>
                <span>v{snap.daemonInfo.protocol_version}</span>
                <span>pid / seq</span>
                <span>
                  {snap.daemonInfo.pid} · #{snap.daemonInfo.seq}
                </span>
                <span>uptime</span>
                <span>{formatUptime(snap.daemonInfo.uptime_secs)}</span>
                <span>db</span>
                <span style={{ wordBreak: "break-all" }}>{snap.daemonInfo.db_path}</span>
                <span>ipc</span>
                <span style={{ wordBreak: "break-all" }}>{snap.daemonInfo.socket_path}</span>
                {snap.daemonInfo.http_url && (
                  <>
                    <span>http</span>
                    <span>{snap.daemonInfo.http_url}</span>
                  </>
                )}
              </div>
            ) : (
              <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
                Waiting for daemon info…
              </div>
            )}
          </div>
        </section>
      </div>

      <section className="card">
        <strong>Daemon configuration (`todo config`)</strong>
        <form className="row-wrap" onSubmit={(e) => void handleSetConfig(e)}>
          <input
            className="input mono"
            style={{ width: 200 }}
            placeholder="key (e.g. default_snooze)"
            value={cfgKey}
            onChange={(e) => setCfgKey(e.target.value)}
          />
          <input
            className="input mono"
            style={{ flex: 1, minWidth: 180 }}
            placeholder="value (e.g. 10m)"
            value={cfgVal}
            onChange={(e) => setCfgVal(e.target.value)}
          />
          <button type="submit" className="btn btn-primary btn-sm" disabled={!cfgKey.trim()}>
            Save key
          </button>
        </form>

        {snap.config.length === 0 ? (
          <div className="empty-state">No custom config keys stored yet.</div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            {snap.config.map((entry) => (
              <div
                key={entry.key}
                className="between"
                style={{
                  padding: "8px 10px",
                  borderRadius: 8,
                  background: "var(--bg-elevated)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <div className="row mono" style={{ fontSize: 12.5 }}>
                  <strong>{entry.key}</strong>
                  <span style={{ color: "var(--text-muted)" }}>=</span>
                  <span>{entry.value}</span>
                </div>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  aria-label={`Remove ${entry.key}`}
                  onClick={() =>
                    void controller.dispatch({
                      op: "config_set",
                      args: { key: entry.key, value: null },
                    })
                  }
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
