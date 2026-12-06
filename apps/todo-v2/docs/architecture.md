# Architecture & Platform-Agnostic Contract

This document defines the architectural boundaries, wire contract, and OS/compositor/distro-agnosticism invariants for `todo-v2`.

---

## 1. Design Principles

1. **Single State Owner**: Only `todod` opens and writes the SQLite database (WAL mode). Clients never touch SQLite directly, eliminating lock races and duplicated rules.
2. **Zero Domain Duplication**: All task, board, focus, alarm, timer, recurrence, time-parsing, and undo rules live strictly inside `crates/core`. CLI, Tray, Web, and Desktop GUI are thin presentation layers.
3. **OS-, Compositor-, and Distro-Agnostic by Construction**:
   - `crates/protocol` and `crates/core` contain **zero** OS, init-system, display-server, or desktop-environment imports.
   - All OS touchpoints live behind small, explicit adapter boundaries selected by Cargo target `cfg` attributes and runtime capability detection.
   - Never hardcode a Linux distribution, init system (`systemd` vs. OpenRC/runit/s6), display server (Wayland vs. X11), compositor/DE (KDE Plasma, Hyprland, Sway, GNOME, XFCE), notification daemon, status bar, or shell.
4. **Zero-Polling Efficiency**:
   - `todod` sleeps until the exact `next_wakeup_at` timestamp (woken only by mutations, due instants, or OS wake signals).
   - Clients receive timestamps (`ends_at`, `fires_at`) and compute countdown ticks locally only while a timer/focus session is active.
5. **Fast Builds & Low Footprint**:
   - Compact Rust workspace, owned types in `core`, synchronous CLI without an async runtime, and a Web/Tauri GUI that consumes 0 MB RAM when closed.

---

## 2. Hub-and-Spoke System Topology

```text
  ┌──────────┐  ┌────────────┐  ┌──────────────────────────┐  ┌──────────────┐
  │ todo CLI │  │ todo-tray  │  │ Web / Desktop GUI (later)│  │ Scripts/Bars │
  │  (sync)  │  │ (native)   │  │   React + TS / Tauri v2  │  │ (NDJSON/RPC) │
  └────┬─────┘  └─────┬──────┘  └────────────┬─────────────┘  └──────┬───────┘
       │              │                      │                       │
       └──────────────┴──────────┬───────────┴───────────────────────┘
                                 │  todo-protocol (NDJSON / HTTP+WS)
                                 │  Local IPC: Unix Socket | Windows Named Pipe
                                 ▼
  ┌──────────────────────────────────────────────────────────────────────────┐
  │                             todod (Daemon)                               │
  │  ┌──────────────┐   ┌────────────────────┐   ┌────────────────────────┐  │
  │  │ Command Bus  │──▶│  Event Bus (PubSub)│   │ Zero-Polling Scheduler │  │
  │  └──────┬───────┘   └─────────┬──────────┘   │  + OS Wake Recovery    │  │
  │         │                     │              └───────────┬────────────┘  │
  │         ▼                     ▼                          ▼               │
  │  ┌────────────────────────────────────────────────────────────────────┐  │
  │  │               todo-core  (100% OS-free library)                    │  │
  │  │  Tasks · Boards · Focus · Alarms/Timers · Parser · Undo · SQLite   │  │
  │  └───────────────────────────────┬────────────────────────────────────┘  │
  └──────────────────────────────────┼───────────────────────────────────────┘
                                     │
                 ┌───────────────────┴───────────────────┐
                 ▼                                       ▼
     ┌───────────────────────┐               ┌───────────────────────┐
     │   SQLite (WAL mode)   │               │   Platform Adapters   │
     │  UUIDv7 + short refs  │               │ Notify · Audio · Wake │
     │   + events undo log   │               │  Hooks · Paths · Init │
     └───────────────────────┘               └───────────────────────┘
```

---

## 3. Workspace Layer Boundaries

| Crate / Dir | Responsibility | Allowed Dependencies | Forbidden |
|---|---|---|---|
| `crates/protocol` | Versioned wire envelopes (`RequestEnvelope`, `ServerMessage`), `Command`, `Query`, `Event`, `EntityRef`, and shared projections (`StatusSummary`, `TaskView`, `AlarmView`, `FocusView`, `BoardView`). | Pure data crates (`serde`, `chrono`, `uuid`, optional `ts-rs`). | Any `std::fs`, networking, async runtime, or OS APIs. |
| `crates/ipc` | Local IPC endpoint resolution, OS-agnostic paths, synchronous client (for CLI), and async server/client transport (Unix Domain Sockets + Windows Named Pipes). | `todo-protocol`, `std` (optional `tokio` feature). | Domain logic, SQLite, UI/DE crates. |
| `crates/core` | Deterministic domain engine, SQLite WAL schema & migrations, injectable `Clock`, time/duration parser, recurrence, FTS5 search, event/undo log. | `todo-protocol`, `rusqlite`, `chrono`, `uuid`, `thiserror`. | Networking, D-Bus, audio, process spawning, UI, OS-specific branches. |
| `crates/daemon` (`todod`) | Sole `Core` owner, local IPC server (+ opt-in HTTP/WS), broadcast Event Bus, zero-polling scheduler, OS adapters (notifications, audio, wake, hooks). | `todo-core`, `todo-ipc`, `todo-protocol`, `tokio`, OS adapter crates behind `cfg`. | Direct UI rendering or client-specific formatting. |
| `crates/cli` (`todo`) | Synchronous terminal client: arg parsing, terminal formatting (`list`, `panel`, `tree`, `status`), shell completions, service management commands. | `todo-protocol`, `todo-ipc`, `clap`. | Direct SQLite access, `tokio`, business rules. |
| `crates/tray` (`todo-tray`) | Lightweight persistent subscriber rendering native tray chrome from `StatusSummary`. | `todo-protocol`, `todo-ipc`, `ksni` (Linux), `tray-icon` + `tao` (macOS/Windows). | Direct SQLite access, GTK on Linux, domain calculations. |
| `web/` *(planned)* | Single React + TypeScript UI running in browsers and Tauri v2, consuming generated TS types from `crates/protocol`. | Web APIs / Tauri shell + HTTP/WS RPC client. | Duplicated domain logic or direct DB access. |

---

## 4. Wire Protocol Contract (`todo-protocol`)

All transports carry identical JSON messages:
- **Local IPC (Unix Domain Socket / Windows Named Pipe)**: Newline-delimited JSON (**NDJSON**), one envelope per line.
- **Web / Desktop GUI (planned)**: `POST /rpc` for single request/response and `GET /ws` for bidirectional RPC + live `Event` frames.

### Envelopes
- **Client → Daemon (`RequestEnvelope`)**:
  - `{ "id": 1, "v": 1, "kind": "command", "payload": { "op": "...", "args": { ... } } }`
  - `{ "id": 2, "v": 1, "kind": "query", "payload": { "op": "...", "args": { ... } } }`
  - `{ "id": 3, "v": 1, "kind": "subscribe" }`
- **Daemon → Client (`ServerMessage`)**:
  - `{ "kind": "response", "id": 1, "ok": true, "result": { "type": "...", "data": { ... } } }`
  - `{ "kind": "response", "id": 1, "ok": false, "error": { "code": "...", "message": "..." } }`
  - `{ "kind": "event", "payload": { "event": "state_changed", "data": { "seq": 42, "summary": { ... } } } }`

### Key Contract Rules
1. **Protocol Version Guard**: Every request carries `"v": PROTOCOL_VERSION`. Mismatches return a structured `protocol_mismatch` error immediately.
2. **Dual Entity References (`EntityRef`)**: Every task and alarm has a stable **UUIDv7** primary key plus a short numeric ID for terminal ergonomics. GUI, Tray, and scripts always send UUIDs; CLI users may type `#4` or `4`.
3. **Raw Human Expressions**: Clients pass raw duration/time expressions (`"25m"`, `"tomorrow 7:15"`) in `Command` payloads so `todo-core` is the single parser across CLI, Tray, and GUI.
4. **Shared Projections (`StatusSummary`)**: Every mutation emits `Event::StateChanged { seq, summary }` with a monotonically increasing `seq` number so every connected client converges on identical state without polling.

---

## 5. Platform Adapter Matrix

| Capability | Linux / BSD | macOS | Windows | Fallback / Headless |
|---|---|---|---|---|
| **Data Directory** | `$TODO_V2_DATA_DIR` → `$XDG_DATA_HOME/todo-v2` → `~/.local/share/todo-v2` | `$TODO_V2_DATA_DIR` → `~/Library/Application Support/todo-v2` | `$TODO_V2_DATA_DIR` → `%APPDATA%\todo-v2` | Local `.todo-v2` |
| **Local IPC** | Unix Domain Socket (`0600`) in `$XDG_RUNTIME_DIR/todo-v2/` (or user temp dir) | Unix Domain Socket (`0600`) in user temp dir | Named Pipe `\\.\pipe\todo-v2-<user>` (`reject_remote_clients`) | Override via `$TODO_V2_SOCKET` |
| **System Tray** | Pure Rust `ksni` (StatusNotifierItem + `dbusmenu` over D-Bus; KDE Plasma, Hyprland/Waybar, Sway, GNOME, XFCE — zero GTK) | Native `NSStatusBar` + live menu bar title (`tray-icon` + `tao`) | Native bottom taskbar `Shell_NotifyIcon` (`tray-icon` + `tao`) | Not started on headless hosts |
| **Notifications** | D-Bus `org.freedesktop.Notifications` with action buttons | `UNUserNotificationCenter` with actions | Native Toast notifications with actions | Graceful no-op when headless/SSH |
| **Sleep / Wake** | D-Bus `org.freedesktop.login1` (`PrepareForSleep`) + monotonic/wall-clock drift check | `NSWorkspace.didWakeNotification` + drift check | `WM_POWERBROADCAST` + drift check | Monotonic vs. wall-clock drift check |
| **Autostart / Init** | `systemd --user` (`todod.service` on `default.target`, `todo-tray.service` on `graphical-session.target`); XDG Autostart + OpenRC/runit/s6 templates when non-systemd | `launchd` `LaunchAgent` plist (`todod`) + Aqua agent (`todo-tray`) | Current-user Task Scheduler / Startup entry | Manual or transparent CLI auto-start |
| **Command Hooks (`--run`)** | `/bin/sh -c <cmd>` with optional `cwd` | `/bin/sh -c <cmd>` with optional `cwd` | `cmd /C <cmd>` with optional `cwd` | Async non-blocking spawn |

---

## 6. Checklist for Adding New Clients or Platform Adapters

### Adding a New Client (e.g. Web UI, Neovim plugin, status bar helper)
- [ ] Speak `todo-protocol` over `crates/ipc` (local) or `POST /rpc` + `/ws` (HTTP/WS) — never open `todo.db` directly.
- [ ] Subscribe to `Event::StateChanged` and key UI refreshes on `summary.seq` rather than polling.
- [ ] Send raw user time/duration strings to `todod`; never re-implement parsing or due/overdue rules client-side.
- [ ] Use `EntityRef::Uuid` for programmatic actions so clicks and automation never break on renumbering.

### Adding or Updating a Platform Adapter
- [ ] Place all OS-specific code behind a `#[cfg(...)]` module in `crates/ipc`, `crates/daemon`, or `crates/tray` — never in `crates/protocol` or `crates/core`.
- [ ] Detect optional runtime capabilities (D-Bus session bus, `logind`, `systemctl`, audio sink) gracefully at runtime rather than assuming a distro, compositor, or DE.
- [ ] Ensure headless / SSH sessions degrade cleanly without panicking or blocking daemon execution.
- [ ] Keep all paths and sockets user-scoped (`0600` / `0700` on Unix, local-only DACL / `reject_remote_clients` on Windows).
