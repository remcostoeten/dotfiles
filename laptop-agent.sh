#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then
    echo "Run this as your own user, not with sudo." >&2
    exit 1
fi

DOTFILES="${DOTFILES:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
AGENTS_MD="$DOTFILES/configs/agents/AGENTS.md"
SKILLS="$DOTFILES/configs/agents/skills"

function log {
    printf '\033[1;34m==>\033[0m %s\n' "$1"
}

function warn {
    printf '\033[1;33m!!\033[0m %s\n' "$1"
}

function link {
    local target="$1" dest="$2"
    mkdir -p "$(dirname "$dest")"
    if [ -e "$dest" ] && [ ! -L "$dest" ]; then
        mv "$dest" "$dest.bak.$(date +%s)"
        warn "Backed up existing $dest"
    fi
    ln -sfn "$target" "$dest"
    log "Linked $dest"
}

[ -f "$AGENTS_MD" ] || { warn "Missing $AGENTS_MD, clone dotfiles to $DOTFILES first"; exit 1; }

if ! command -v agent-desktop >/dev/null 2>&1; then
    command -v npm >/dev/null 2>&1 || { warn "npm not found, run setup/setup.sh first"; exit 1; }
    log "Installing agent-desktop"
    prefix="$(npm config get prefix)"
    if [ -w "$prefix/lib" ] || [ -w "$prefix" ]; then
        npm install -g agent-desktop@1.2.0
    else
        npm install -g --prefix "$HOME/.local" agent-desktop@1.2.0
        export PATH="$HOME/.local/bin:$PATH"
    fi
fi
log "agent-desktop $(agent-desktop version 2>/dev/null | head -1)"

link "$AGENTS_MD" "$HOME/.claude/CLAUDE.md"
link "$AGENTS_MD" "$HOME/.codex/AGENTS.md"
link "$AGENTS_MD" "$HOME/.gemini/GEMINI.md"
link "$SKILLS" "$HOME/.claude/skills"
link "$SKILLS" "$HOME/.agents/skills"

if command -v claude >/dev/null 2>&1; then
    if claude mcp get agent-desktop >/dev/null 2>&1; then
        log "Claude: agent-desktop already registered"
    else
        claude mcp add -s user agent-desktop -- agent-desktop mcp
        log "Claude: registered agent-desktop"
    fi
else
    warn "claude not installed, skipped"
fi

if command -v codex >/dev/null 2>&1; then
    if grep -q '^\[mcp_servers.agent-desktop\]' "$HOME/.codex/config.toml" 2>/dev/null; then
        log "Codex: agent-desktop already registered"
    else
        mkdir -p "$HOME/.codex"
        cat >>"$HOME/.codex/config.toml" <<'EOF'

[mcp_servers.agent-desktop]
command = "agent-desktop"
args = ["mcp"]
env_vars = ["WAYLAND_DISPLAY", "DISPLAY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"]
EOF
        log "Codex: registered agent-desktop"
    fi
else
    warn "codex not installed, skipped"
fi

if command -v gemini >/dev/null 2>&1; then
    if grep -q '"agent-desktop"' "$HOME/.gemini/settings.json" 2>/dev/null; then
        log "Gemini: agent-desktop already registered"
    else
        gemini mcp add -s user agent-desktop agent-desktop mcp
        log "Gemini: registered agent-desktop"
    fi
else
    warn "gemini not installed, skipped"
fi

agent-desktop permissions || true

log "Done. Start Brave once from the app launcher so it runs with accessibility on."
log "For the macOS VM, paste $DOTFILES/laptop-macos-vm.prompt.md into an agent session."
