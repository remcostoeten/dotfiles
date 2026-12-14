---
name: remco-machine
description: "Facts and standing rules for Remco's own machine and shell: what never to kill, how to stop servers safely, parallel sessions in one checkout, keyboard and input constraints, desktop and browser control, and where his own tooling lives. Use for any task that runs commands, starts or stops processes, touches system config, keyboard or mouse settings, operates a desktop app or browser, uses scratch projects, or says a capability is unavailable."
---

# Remco machine

## The machine

- Arch Linux, KDE Plasma on Wayland, 16 GB of RAM, Brave as the browser, Bun as the default runtime.
- The login shell is fish and the tool shell is zsh. Fish does not word-split variables, so `cmd $FILES` passes one argument. Pipe through `xargs` instead.
- Chrome and Brave opened by automation land on the real Wayland desktop whenever `WAYLAND_DISPLAY` is set. For screenshots that must not show on screen, use the `desktop-screenshots` skill.
- Bun test runs are limited: `bun test --parallel=2 --max-concurrency=2`, never two runs or a run beside a build. A hook enforces the flags.
- `PYTHONDONTWRITEBYTECODE=1` is set, so a long-running Python daemon recompiles on every start. Keep memory-sensitive services as a tiny launcher that imports a module.

## Processes and apps

- Never close, kill or restart a running user app without asking: Steam, games, browsers, editors. If a config change needs the app closed, ask him to close it and carry on after.
- Do not use `pkill -f` or `pgrep -f` with a pattern that also appears in your own command. The tool shell matches itself and dies with exit 144. Use `-x`, a `^` anchored pattern, the bracket form `[c]li.js`, or the PID you started. A hook blocks the broad forms.
- Stop a server by the PID you started, after checking `/proc/<pid>/cmdline`. Never by port. Other sessions run servers here too, so start yours on an unused port.

## Parallel sessions

- He often sends the same or overlapping requests to several threads. Another agent may be changing the same checkout, remote or worktree while you work.
- Re-read `git status` and the worktree list before each mutating step, and read the sibling thread's last message when state changes unexpectedly.
- When a typecheck or format check fails on files you did not touch, report them as another session's work and do not fix them.
- Before the first write in a worktree an orchestrator created, run `ls -l /proc/*/cwd | grep <worktree>`. Two agents in one worktree overwrite each other. If files you never created appear, stop and name the PID.
- Build releases from a clean worktree so another session's half-finished files do not ship.

## Keyboard and input

- For any report of keys, mouse buttons or shortcuts behaving wrongly, read the Kearn MCP first: `kearn_module_state` for `keyboards` and `mice`, including the firmware keymap and its change history. Only then look at keyd, KDE shortcuts and app code. Do not ask him for key recordings before that.
- Never add a CapsLock remap unless he asks again in his own words. The Zoom65 firmware swaps CapsLock and Left Ctrl, and the keymap is already counter-swapped on purpose. Do not correct it.
- He types on a 60% keyboard with no function keys. Never make F keys, Home, End, PageUp, PageDown or the Menu key the only route to an action. Give a letter or `Mod+` binding, and a `Shift+arrow` alias for Home, End, PageUp and PageDown.
- His messages can arrive with missing letters, notably `d`. Read typos charitably.

## Tooling and scratch work

- Before saying a capability is unavailable, search `~/.config/dotfiles/bin`, `~/.config/dotfiles/scripts` and `~/.config/<tool>`. He keeps his own CLIs for Bitbucket pipelines, releases and more, and both bin folders are on PATH.
- A scratch project under a `.cache` folder needs its own `package.json` (`bun init -y`) before `bun add`. Without one, Bun walks up and edits the repo root `package.json` and lockfile. Check `git status` afterwards.
- Never close an app or window without asking first, and ask before anything irreversible.

## Desktop and browser control

- The rules for both tools are in the global `AGENTS.md`. This section only covers how they work here.
- `agent-desktop` can see and operate desktop apps: snapshot, click, type and screenshot. Run `agent-desktop skills get desktop` and `agent-desktop skills get platform` before first use.
- Teams only shows up when it is started with `ACCESSIBILITY_ENABLED=1 /opt/teams-for-linux/teams-for-linux --ozone-platform=x11 --force-renderer-accessibility`.
- Web pages go through `agent-desktop` in his own Brave. `agent-browser` is only for when he or the project asks for it.

## Hooks

`~/.claude/settings.json` blocks Claude attribution, broad `pkill -f`, glob branch deletes and unlimited `bun test`, and flags em dashes and comments after edits. The scripts live in `~/.t3/projects/personal-agent-setup/src/hooks`.
