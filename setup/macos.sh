#!/bin/bash
set -uo pipefail

usage() {
  cat <<'EOF'
Usage: bash macos.sh [--ios] [--ssh] [--undo]

  (no flags)  Debloat, then install apps, CLI tools and configs
  --ios       Also install Xcodes, which downloads Xcode
  --ssh       Also turn on Remote Login
  --undo      Turn the disabled background services and update settings back on

Safe to run again. Log: ~/macos-setup.log
EOF
}

CASKS=(
  ghostty
  brave-browser
  visual-studio-code
  1password
  alt-tab
  claude-code
  codex
  font-comic-shanns-mono-nerd-font
)

# Homebrew has no Intel bottles for these, mise downloads the upstream binaries.
TOOLS=(
  node@lts
  bun@latest
  pnpm@latest
  go@latest
  uv@latest
  gh@latest
  neovim@latest
  starship@latest
  fzf@latest
  ripgrep@latest
  fd@latest
  bat@latest
  zoxide@latest
  jq@latest
  lazygit@latest
)

AGENTS=(
  com.apple.Siri.agent
  com.apple.assistantd
  com.apple.siriknowledged
  com.apple.suggestd
  com.apple.parsecd
  com.apple.intelligenceflowd
  com.apple.intelligencecontextd
  com.apple.intelligenceplatformd
  com.apple.generativeexperiencesd
  com.apple.knowledgeconstructiond
  com.apple.photoanalysisd
  com.apple.mediaanalysisd
  com.apple.gamed
  com.apple.newsd
  com.apple.tipsd
  com.apple.financed
  com.apple.homed
  com.apple.ScreenTimeAgent
  com.apple.ap.adprivacyd
  com.apple.ap.promotedcontentd
  com.apple.triald
)

BUNDLED_APPS=(GarageBand iMovie Keynote Numbers Pages)

DOTFILES_REPO=https://github.com/remcostoeten/dotfiles.git
UPDATE_PREFS=/Library/Preferences/com.apple.SoftwareUpdate
FAILED=()
WITH_IOS=0
WITH_SSH=0
UNDO=0

say() { printf '\n\033[1;34m==> %s\033[0m\n' "$1"; }

try() {
  local label=$1
  shift
  if "$@"; then
    echo "ok      $label"
  else
    echo "FAILED  $label"
    FAILED+=("$label")
  fi
}

parse_flags() {
  local flag
  for flag in "$@"; do
    case $flag in
      --ios) WITH_IOS=1 ;;
      --ssh) WITH_SSH=1 ;;
      --undo) UNDO=1 ;;
      -h | --help) usage; exit 0 ;;
      *) usage; exit 2 ;;
    esac
  done
}

check_machine() {
  if [ "$(uname -s)" != Darwin ]; then
    echo "Run this inside macOS." >&2
    exit 1
  fi
  if [ "$(id -u)" -eq 0 ]; then
    echo "Run this as your normal user, without sudo." >&2
    exit 1
  fi
}

start_sudo() {
  sudo -v || exit 1
  while kill -0 "$$" 2>/dev/null; do
    sudo -n true 2>/dev/null
    sleep 50
  done &
  SUDO_LOOP=$!
  trap 'kill "$SUDO_LOOP" 2>/dev/null' EXIT
}

set_agents() {
  local action=$1 label
  for label in "${AGENTS[@]}"; do
    if [ -f "/System/Library/LaunchAgents/$label.plist" ]; then
      try "$action $label" launchctl "$action" "gui/$(id -u)/$label"
    fi
  done
}

undo() {
  say "Turning background services back on"
  set_agents enable
  sudo defaults delete "$UPDATE_PREFS" AutomaticDownload 2>/dev/null
  sudo defaults delete "$UPDATE_PREFS" AutomaticallyInstallMacOSUpdates 2>/dev/null
  defaults delete com.apple.assistant.support "Assistant Enabled" 2>/dev/null
  defaults delete com.apple.dock persistent-apps 2>/dev/null
  killall Dock
  echo "Done. Restart macOS to load the services again."
}

debloat() {
  local app
  say "Removing bundled apps"
  for app in "${BUNDLED_APPS[@]}"; do
    if [ -d "/Applications/$app.app" ]; then
      try "remove $app" sudo rm -rf "/Applications/$app.app"
    fi
  done

  say "Disabling Siri, Apple Intelligence, photo analysis and ads"
  set_agents disable
  defaults write com.apple.assistant.support "Assistant Enabled" -bool false

  say "Stopping automatic macOS updates and sleep"
  sudo defaults write "$UPDATE_PREFS" AutomaticDownload -bool false
  sudo defaults write "$UPDATE_PREFS" AutomaticallyInstallMacOSUpdates -bool false
  sudo pmset -a sleep 0 displaysleep 0 disksleep 0
}

set_preferences() {
  say "Setting Finder, Dock and keyboard preferences"
  defaults write NSGlobalDomain AppleShowAllExtensions -bool true
  defaults write NSGlobalDomain AppleInterfaceStyle -string Dark
  defaults write NSGlobalDomain KeyRepeat -int 2
  defaults write NSGlobalDomain InitialKeyRepeat -int 15
  defaults write NSGlobalDomain ApplePressAndHoldEnabled -bool false
  defaults write NSGlobalDomain NSAutomaticWindowAnimationsEnabled -bool false
  defaults write NSGlobalDomain NSAutomaticSpellingCorrectionEnabled -bool false
  defaults write NSGlobalDomain NSAutomaticQuoteSubstitutionEnabled -bool false
  defaults write NSGlobalDomain NSAutomaticDashSubstitutionEnabled -bool false
  defaults write com.apple.finder AppleShowAllFiles -bool true
  defaults write com.apple.finder ShowPathbar -bool true
  defaults write com.apple.finder FXPreferredViewStyle -string Nlsv
  defaults write com.apple.desktopservices DSDontWriteNetworkStores -bool true
  defaults write com.apple.dock persistent-apps -array
  defaults write com.apple.dock autohide -bool true
  defaults write com.apple.dock autohide-delay -float 0
  defaults write com.apple.dock show-recents -bool false
  defaults write com.apple.dock launchanim -bool false
  defaults write com.apple.dock mru-spaces -bool false
  killall Finder Dock 2>/dev/null
}

install_homebrew() {
  say "Installing Homebrew and the Command Line Tools"
  if [ ! -x /usr/local/bin/brew ] && [ ! -x /opt/homebrew/bin/brew ]; then
    local installer
    installer=$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh) || return 1
    NONINTERACTIVE=1 /bin/bash -c "$installer" || return 1
  fi
  if [ -x /opt/homebrew/bin/brew ]; then
    eval "$(/opt/homebrew/bin/brew shellenv)"
  else
    eval "$(/usr/local/bin/brew shellenv)"
  fi
  brew analytics off
}

install_cask() {
  brew list --cask "$1" >/dev/null 2>&1 || brew install --cask "$1"
}

install_apps() {
  local cask
  say "Installing apps"
  for cask in "${CASKS[@]}"; do
    try "$cask" install_cask "$cask"
  done
  if [ "$WITH_IOS" -eq 1 ]; then
    try xcodes-app install_cask xcodes-app
  fi
}

install_mise() {
  [ -x "$HOME/.local/bin/mise" ] && return 0
  local installer
  installer=$(curl -fsSL https://mise.run) || return 1
  sh -c "$installer"
}

install_tools() {
  local tool
  say "Installing CLI tools"
  try mise install_mise
  for tool in "${TOOLS[@]}"; do
    try "$tool" "$HOME/.local/bin/mise" use --global --yes "$tool"
  done
}

install_fish() {
  [ -x /usr/local/bin/fish ] && return 0
  local release version package
  release=$(curl -fsSLo /dev/null -w '%{url_effective}' https://github.com/fish-shell/fish-shell/releases/latest) || return 1
  version=${release##*/}
  package=$(mktemp -d)/fish.pkg
  curl -fsSL -o "$package" "https://github.com/fish-shell/fish-shell/releases/download/$version/fish-$version.pkg" || return 1
  sudo installer -pkg "$package" -target /
}

use_fish() {
  [ -x /usr/local/bin/fish ] || return 1
  grep -qx /usr/local/bin/fish /etc/shells || echo /usr/local/bin/fish | sudo tee -a /etc/shells >/dev/null
  sudo chsh -s /usr/local/bin/fish "$USER"
}

keep_existing() {
  if [ -e "$1" ]; then
    echo "kept    $1"
    return 0
  fi
  mkdir -p "$(dirname "$1")"
  return 1
}

write_fish_config() {
  keep_existing "$HOME/.config/fish/config.fish" && return 0
  cat >"$HOME/.config/fish/config.fish" <<'EOF'
set -g fish_greeting
fish_add_path $HOME/.local/bin

for brew in /opt/homebrew/bin/brew /usr/local/bin/brew
    test -x $brew; and $brew shellenv fish | source
end

if status is-interactive
    $HOME/.local/bin/mise activate fish | source
    type -q starship; and starship init fish | source
    type -q zoxide; and zoxide init fish | source
    type -q fzf; and fzf --fish | source

    alias g git
    alias lg lazygit
    alias cl claude
    alias p pnpm
    alias v nvim
    alias c clear
    alias .. 'cd ..'
    alias ... 'cd ../..'
else
    $HOME/.local/bin/mise activate fish --shims | source
end
EOF
}

write_ghostty_config() {
  keep_existing "$HOME/.config/ghostty/config" && return 0
  cat >"$HOME/.config/ghostty/config" <<'EOF'
command = /usr/local/bin/fish
theme = noir
font-family = "ComicShannsMono Nerd Font"
font-size = 15.5
adjust-cell-height = 6%
cursor-style = underline
cursor-style-blink = false
shell-integration-features = no-cursor
window-padding-x = 14
window-padding-y = 14
window-padding-balance = true
confirm-close-surface = false
EOF
}

copy_config() {
  keep_existing "$2" && return 0
  cp -R "$1" "$2"
}

install_configs() {
  local checkout
  say "Installing configs"
  checkout=$(mktemp -d)/dotfiles
  git clone --quiet --depth 1 --filter=blob:none --sparse "$DOTFILES_REPO" "$checkout" &&
    git -C "$checkout" sparse-checkout set configs/nvim configs/starship configs/ghostty/themes
  try "nvim config" copy_config "$checkout/configs/nvim" "$HOME/.config/nvim"
  try "starship config" copy_config "$checkout/configs/starship/starship.toml" "$HOME/.config/starship.toml"
  try "ghostty theme" copy_config "$checkout/configs/ghostty/themes/noir" "$HOME/.config/ghostty/themes/noir"
  try "ghostty config" write_ghostty_config
  try "fish config" write_fish_config
}

enable_ssh() {
  say "Turning on Remote Login"
  sudo launchctl enable system/com.openssh.sshd
  sudo launchctl bootstrap system /System/Library/LaunchDaemons/ssh.plist 2>/dev/null
  try "Remote Login" nc -z 127.0.0.1 22
}

report() {
  local item
  say "Finished"
  if [ "${#FAILED[@]}" -gt 0 ]; then
    echo "These failed, run the script again to retry them:"
    for item in "${FAILED[@]}"; do
      echo "  - $item"
    done
  fi
  echo "Restart macOS, then run: gh auth login"
}

main() {
  parse_flags "$@"
  check_machine
  exec > >(tee -a "$HOME/macos-setup.log") 2>&1
  start_sudo
  if [ "$UNDO" -eq 1 ]; then
    undo
    return
  fi
  debloat
  set_preferences
  [ "$WITH_SSH" -eq 1 ] && enable_ssh
  try Homebrew install_homebrew
  if command -v brew >/dev/null; then
    install_apps
  fi
  install_tools
  try fish install_fish
  try "fish as login shell" use_fish
  install_configs
  report
}

main "$@"
