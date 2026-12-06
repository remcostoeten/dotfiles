# todo-v2

OS-, compositor-, and distro-agnostic task, focus, timer, and alarm suite built on a single SQLite-backed Rust daemon (`todod`) and a shared versioned protocol.

## Architecture

| Component | Path | Stack |
| --- | --- | --- |
| Protocol Contract | `crates/protocol` | Rust + `serde` + `ts-rs` (generates `web/src/generated/`) |
| IPC Transport | `crates/ipc` | Unix Domain Sockets (Linux/macOS/BSD) & Windows Named Pipes |
| Core Engine | `crates/core` | Pure domain logic (`wasm32`-ready with `--no-default-features`) + SQLite WAL/FTS5 |
| Background Daemon | `crates/daemon` (`todod`) | Sleep-efficient Tokio scheduler, D-Bus/macOS/WinRT notifications, `rodio` audio, sleep/wake monitor, opt-in `axum` HTTP/WS |
| CLI | `crates/cli` (`todo`) | Ergonomic tasks, epics, multi-board, tree/panel, universal status templates, service manager, shell completions |
| System Tray | `crates/tray` (`todo-tray`) | Zero-GTK/X11 Linux SNI (`ksni`), macOS `NSStatusBar` templates, Windows `Shell_NotifyIcon` |
| Web & Effect-TS Client | `web/` | Effect-TS 4 (`Context.Service`, `Layer`, `SubscriptionRef`, `Stream` + `Schedule`) + React 19 + TypeScript |
| Desktop Shell | `src-tauri/` | Thin Tauri v2 wrapper over `web/dist` (0 MB RAM when closed; auto-discovers local `todod --http`) |

## Quick Start

### 1. Build & test Rust workspace
```bash
cargo test --workspace
cargo build --release
```

### 2. Run daemon with opt-in HTTP + WebSocket (for Web / Tauri GUI)
```bash
# Binds 127.0.0.1:4193 by default and creates a 0600 bearer token in <data_dir>/http.token
todod --http

# Self-hosted mode serving the built Web UI directly (no reverse proxy needed):
cd web && pnpm install && pnpm build && cd ..
todod --http 127.0.0.1:4193 --static-dir web/dist
```

### 3. Run Web UI in dev mode
```bash
cd web
pnpm install
pnpm dev
```

### 4. Regenerate TypeScript contract from Rust
```bash
cargo test -p todo-protocol --features ts export_typescript_bindings
```

### 5. Build Tauri v2 desktop wrapper
```bash
cd web && pnpm build && cd ..
cargo build --manifest-path src-tauri/Cargo.toml --release
```
