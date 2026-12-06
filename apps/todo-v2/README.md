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

## One-Command Install (Linux & macOS)

Builds and installs `todo`, `todod`, `todo-tray`, `todo-desktop`, the Web UI bundle, an OS app launcher (XDG `.desktop` + icon on Linux, `~/Applications/todo-v2.app` on macOS), and registers the autostart background service (`todod --http` + `todo-tray`):

```bash
./scripts/install.sh
```

Headless/CLI-only install (no Web/Tauri GUI):

```bash
./scripts/install.sh --no-gui --no-tray
```

Cross-OS installers (`.dmg`/`.app`, `.AppImage`/`.deb`, `.msi`/`.exe`) are built automatically via `.github/workflows/todo-v2-release.yml` on `todo-v2-v*` tags or manual workflow dispatch.

## Quick Start (Development)

### 1. Build & test Rust workspace
```bash
cargo test --workspace
cargo build --release
```

### 2. Install or run daemon with HTTP + WebSocket (for Web / Tauri GUI)
```bash
# Register OS autostart service (systemd / OpenRC / runit / s6 / launchd / Windows Run) with HTTP + tray:
todo daemon install --with-tray --http

# Or run manually: binds 127.0.0.1:4193 and creates a 0600 bearer token in <data_dir>/http.token
todod --http

# Self-hosted mode serving the built Web UI directly (no reverse proxy needed):
pnpm --dir web install && pnpm --dir web build
todod --http 127.0.0.1:4193 --static-dir web/dist
```

### 3. Run Web UI in dev mode
```bash
pnpm --dir web install
pnpm --dir web dev
```

### 4. Regenerate TypeScript contract from Rust
```bash
cargo test -p todo-protocol --features ts export_typescript_bindings
```

### 5. Build Tauri v2 desktop wrapper
```bash
pnpm --dir web build
cargo build --manifest-path src-tauri/Cargo.toml --release
```
