#!/usr/bin/env bash
set -euo pipefail

# Cross-OS (Linux & macOS) one-command installer for todo-v2:
#   - Builds & installs `todod`, `todo`, `todo-tray`, and (optionally) `todo-desktop`
#   - Builds & installs the static Web UI bundle (`web/dist`)
#   - Installs a native application launcher (Linux XDG .desktop + icon, or macOS ~/Applications/todo-v2.app)
#   - Configures & enables the user background daemon (`--http` + `--static-dir`) and system tray

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

PREFIX="${PREFIX:-${HOME}/.local/bin}"
HTTP_ADDR="${TODO_V2_HTTP_ADDR:-127.0.0.1:4193}"
INSTALL_GUI=1
INSTALL_TRAY=1
INSTALL_SERVICE=1

usage() {
  cat <<'EOF'
Usage: ./scripts/install.sh [options]

Options:
  --prefix DIR        Install binaries to DIR (default: ~/.local/bin)
  --http-addr ADDR    HTTP/WS bind address for todod (default: 127.0.0.1:4193)
  --no-gui            Skip building/installing the Web UI and Tauri desktop app
  --no-tray           Skip installing/enabling the system tray service
  --no-service        Skip `todo daemon install` (only install binaries & launcher)
  -h, --help          Show this help
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix)
      PREFIX="$2"
      shift 2
      ;;
    --http-addr)
      HTTP_ADDR="$2"
      shift 2
      ;;
    --no-gui)
      INSTALL_GUI=0
      shift
      ;;
    --no-tray)
      INSTALL_TRAY=0
      shift
      ;;
    --no-service)
      INSTALL_SERVICE=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

OS_NAME="$(uname -s)"
case "${OS_NAME}" in
  Darwin)
    DATA_ROOT="${HOME}/Library/Application Support/todo-v2"
    ;;
  *)
    DATA_ROOT="${XDG_DATA_HOME:-${HOME}/.local/share}/todo-v2"
    ;;
esac
WEB_DIR="${DATA_ROOT}/web"

echo "==> Building todo-v2 workspace (todod, todo, todo-tray) in release mode"
cargo build --release --manifest-path "${APP_DIR}/Cargo.toml" --workspace

mkdir -p "${PREFIX}"
install -m 755 "${APP_DIR}/target/release/todod" "${PREFIX}/todod"
install -m 755 "${APP_DIR}/target/release/todo" "${PREFIX}/todo"
install -m 755 "${APP_DIR}/target/release/todo-tray" "${PREFIX}/todo-tray"
echo "Installed CLI, daemon & tray to ${PREFIX}"

if [[ "${INSTALL_GUI}" -eq 1 ]]; then
  echo "==> Building Web frontend (React + Effect-TS)"
  if command -v pnpm >/dev/null 2>&1; then
    pnpm --dir "${APP_DIR}/web" install --frozen-lockfile
    pnpm --dir "${APP_DIR}/web" build
  elif command -v npm >/dev/null 2>&1; then
    npm --prefix "${APP_DIR}/web" ci
    npm --prefix "${APP_DIR}/web" run build
  else
    echo "error: pnpm or npm is required to build the Web UI (pass --no-gui to skip)" >&2
    exit 1
  fi

  rm -rf "${WEB_DIR}"
  mkdir -p "${WEB_DIR}"
  cp -R "${APP_DIR}/web/dist/." "${WEB_DIR}/"
  echo "Installed Web UI bundle to ${WEB_DIR}"

  echo "==> Building native Tauri v2 desktop wrapper (todo-desktop)"
  cargo build --release --manifest-path "${APP_DIR}/src-tauri/Cargo.toml"
  install -m 755 "${APP_DIR}/src-tauri/target/release/todo-desktop" "${PREFIX}/todo-desktop"
  echo "Installed todo-desktop to ${PREFIX}/todo-desktop"

  if [[ "${OS_NAME}" == "Darwin" ]]; then
    APP_BUNDLE="${HOME}/Applications/todo-v2.app"
    mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"
    cp "${APP_DIR}/src-tauri/icons/icon.png" "${APP_BUNDLE}/Contents/Resources/icon.png"
    cat > "${APP_BUNDLE}/Contents/MacOS/todo-v2" <<EOF
#!/bin/sh
exec "${PREFIX}/todo-desktop" "\$@"
EOF
    chmod 755 "${APP_BUNDLE}/Contents/MacOS/todo-v2"
    cat > "${APP_BUNDLE}/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>todo-v2</string>
  <key>CFBundleDisplayName</key>
  <string>todo v2</string>
  <key>CFBundleIdentifier</key>
  <string>dev.stoeten.todov2</string>
  <key>CFBundleVersion</key>
  <string>0.1.0</string>
  <key>CFBundleExecutable</key>
  <string>todo-v2</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF
    echo "Installed macOS launcher bundle at ${APP_BUNDLE}"
  else
    APPS_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/applications"
    ICONS_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/icons/hicolor/128x128/apps"
    mkdir -p "${APPS_DIR}" "${ICONS_DIR}"
    install -m 644 "${APP_DIR}/src-tauri/icons/icon.png" "${ICONS_DIR}/todo-v2.png"
    cat > "${APPS_DIR}/todo-v2.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=todo v2
Comment=Local-first tasks, timers, alarms, and focus workspace
Exec=${PREFIX}/todo-desktop
Icon=todo-v2
Terminal=false
Categories=Utility;Office;ProjectManagement;
StartupWMClass=todo-desktop
EOF
    echo "Installed XDG desktop entry at ${APPS_DIR}/todo-v2.desktop"
  fi
fi

if [[ "${INSTALL_SERVICE}" -eq 1 ]]; then
  echo "==> Installing & starting background service"
  SERVICE_ARGS=(daemon install --http "${HTTP_ADDR}")
  if [[ "${INSTALL_TRAY}" -eq 1 ]]; then
    SERVICE_ARGS+=(--with-tray)
  fi
  if [[ "${INSTALL_GUI}" -eq 1 ]]; then
    SERVICE_ARGS+=(--static-dir "${WEB_DIR}")
  fi
  "${PREFIX}/todo" "${SERVICE_ARGS[@]}"
fi

cat <<EOF

Done! todo-v2 is ready:
  - CLI:     ${PREFIX}/todo
  - Daemon:  ${PREFIX}/todod (HTTP/WS: http://${HTTP_ADDR})
  - Tray:    ${PREFIX}/todo-tray
  - Desktop: ${PREFIX}/todo-desktop

Make sure '${PREFIX}' is in your PATH.
EOF
