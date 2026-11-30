---
name: tauri-webview-perf
description: Triage and fix a Tauri (or any WebKitGTK / wry webview) desktop app that feels slow, laggy, janky, "not 60 fps", sluggish when opening dialogs or menus, slow to switch pages, tables or tabs, or choppy when scrolling, especially on Linux. Ships a measurement rig that runs the frontend inside the real WebKitGTK engine without a Rust build (click-to-paint, React commits per interaction by component, forced layouts with stacks, WebKit timelines, frame pacing per rendering path), a driver that runs the same scenarios inside a real Tauri debug binary, a drop-in Rust module that picks the GPU rendering path on Linux with a safe software fallback, and a catalogue of the WebKitGTK, Tailwind 4, Radix and React traps that cost the most. Use this whenever a Tauri, wry or WebKitGTK app needs to feel instant, whenever someone says a desktop web app feels slower than it should, whenever Chromium numbers look fine but the Linux app does not, and before guessing at React optimizations in such an app. Prefer it over Lighthouse-style audits and over Chromium-based profiling for these apps.
---

# Tauri webview performance

A Tauri app on Linux runs in WebKitGTK, not Chromium. WebKitGTK renders on the
CPU by default in most setups, lays out and styles with different costs, and
caps frame pacing differently. Profiling the frontend in Chrome therefore finds
the wrong problems. This skill measures in the real engine and fixes in order
of leverage.

Two facts from the project this was built on (a database client, React 18,
Radix, Tailwind 4, 4K display) set expectations:

- Switching the rendering path took animations from 19 fps to 45 fps. No
  frontend change comes close, so the renderer is always checked first.
- The frontend work that mattered was not "React is slow". It was a handful of
  specific traps: one CSS selector that restyled the whole app on every
  overlay, a scroll-lock library, exit animations, focus selectors, state
  cascades after navigation. Each has a signature in the rig's output.

## Rules of engagement

- Measure before changing anything, and save the output. A fix without a
  before number cannot be reported.
- Trust counts over timings. React commits, components rendered, layout
  records and painted areas do not move with machine load. Milliseconds do.
- Do not start a Rust build until the frontend work is done. The rig needs
  only a static frontend build. One final build at the end verifies the binary.
- One interaction at a time: measure, attribute, fix, measure again, commit.
- Keep a list of every behaviour change (removed animation, changed focus or
  keyboard handling). The user must be told about each one.

## Workflow

### 1. Check the machine and the engine

```bash
scripts/rig/rig.sh doctor
```

It reports the WebKitGTK version, session type, display modes and whether an
NVIDIA driver is loaded. Requirements: Linux with a display, Python 3 with
PyGObject, the GTK 3 and WebKit2 4.1 typelibs, Bun.

### 2. Renderer first

Serve a production build of the frontend and compare the three rendering paths
with the synthetic probe (it needs no app config):

```bash
scripts/rig/rig.sh serve path/to/dist 4184 &
RIG_W=3840 RIG_H=2112 scripts/rig/rig.sh matrix http://127.0.0.1:4184/
```

Use the user's real window size. `transform`, `opacity` and `scroll` far below
`idle` under `software` means the app is CPU-bound on painting and the renderer
is the first fix. Read `references/renderer.md` for what each path is, how to
choose between them, the NVIDIA specifics and how to install
`assets/linux_renderer.rs`, which picks the path at startup and falls back to
software if a GPU launch never paints.

If a debug binary already exists, check which path the app really uses:

```bash
scripts/real-binary/run.sh path/to/target/debug/app probe
```

### 3. Get the app into the rig

The rig loads a URL in a bare WebKitGTK window, so the frontend must run
without the Tauri backend. In order of preference:

1. The app already has a browser or mock mode. Use it, with fixtures large
   enough to hurt (hundreds of list items, thousands of rows).
2. Add one: a data-provider seam with a mock adapter is the cleanest way and
   pays for itself in tests.
3. No mock mode and no time for one: skip the static rig and run the same
   scenarios in the real binary with `scripts/real-binary/run.sh`. It needs a
   debug build, so do the renderer check and read `references/traps.md` for
   static hits while that build runs.

Then describe the app's interactions in a config file. Copy
`assets/rig.app.template.js` to `rig.app.js` in the project and fill it in:
`ready`, one entry per interaction the user called slow (`action` is the timed
synchronous trigger, `done` says when the DOM shows the result), and the
scrollers. `examples/dora.rig.app.js` is a complete real one. Prefer stable
selectors (`role`, `aria-label`, `data-*`). Add `data-*` hooks to the app
rather than matching on class names.

Build twice: the normal production build for timings, and a profiling build
for attribution. For Vite, copy `assets/vite.profile.config.ts` next to the
app's `vite.config` and build with `--config vite.profile.config.ts`. It
aliases `react-dom` to its profiling entry and turns minification off so
component and function names survive.

### 4. Baseline

```bash
export RIG_APP=$PWD/rig.app.js
RIG_W=3840 RIG_H=2112 scripts/rig/rig.sh measure http://127.0.0.1:4184/ | tee baseline.txt
```

`painted` is what the user waits for. Budgets that feel instant: `sync` under
8 ms, `painted` under 100 ms for a cached navigation and under 150 ms for an
overlay, one or two React commits per interaction, 60 fps while scrolling.
A row marked `TIMEOUTS` means the `done` condition never became true: fix the
config before reading the numbers.

Measure under `RIG_MODE=software` even when the app will ship on a GPU path.
Software rendering is the fallback every user can land on, and it makes paint
and style cost visible.

### 5. Attribute, one interaction at a time

Run these against the profiling build, for the slowest interaction first:

```bash
scripts/rig/rig.sh attrib   http://127.0.0.1:4186/ openPage   # which components rendered, in which commit
scripts/rig/rig.sh layout   http://127.0.0.1:4186/ openPage   # DOM calls that forced layout, with stacks
scripts/rig/rig.sh timeline http://127.0.0.1:4186/ openPage   # style, layout, paint records and JS self time
```

Then match what you see against this table and open `references/traps.md` at
the named entry for the detection details and the fix.

| Signature in the output | Likely trap |
| --- | --- |
| `RecalculateStyles` of 30 ms or more whenever an overlay opens or closes | Root is last child; scroll lock; body style writes |
| `focus` or `blur` slow in `layout`, or style recalcs after every focus change | Focus selectors on ancestors |
| `ready` for a close is 200 to 350 ms while `sync` is near zero | Exit animations keep it mounted |
| Many commits, the first small and later ones large | Effect cascades after navigation |
| Commits whose roots are the router or a URL-sync component | URL writes through the router |
| One commit renders hundreds of unrelated components | Context used as a store; unstable props into memoized hosts |
| A refresh that returns the same data renders rows | No structural sharing on refetch |
| `offsetWidth`, `scrollWidth`, `getBoundingClientRect` in `layout` with stacks in render or effects | Measuring during render; Radix `useSize` |
| Idle fps below the display rate, or `Paint` records while nothing happens | Infinite animations and polling |
| `Paint` with a full-window clip on small changes | `backdrop-filter`, large blurred shadows, `transition: all` |
| Scroll fps low, `Paint` dominant | Renderer (step 2), then row paint cost |
| `sync` large with JS self time in one function | Synchronous work in the handler; IPC or WASM call on the interaction path |

`timeline custom` profiles any expression when an interaction does not fit the
config. See `scripts/rig/README.md`.

### 6. Fix in order of leverage

1. Renderer path.
2. Whole-app style recalculation on overlays (root sibling, scroll lock).
3. Focus selectors.
4. Exit animations and enter durations over 100 ms on things opened constantly.
5. Commit cascades on navigation, then render scope (stores with selectors,
   stable props, hidden views that must not commit).
6. Forced layouts in render and effects.
7. IPC shape: one round trip per user action, no polling for a result, no
   large payload re-serialized on every call.
8. Idle cost: infinite animations, timers.
9. Paint cost of what remains (scrolling lists, shadows, filters).

After each fix re-run `measure` and `attrib` for that interaction only (the
second argument selects interactions) and commit. Add a test that pins the
invariant where the project has a render-count harness, for example "a cached
navigation commits once".

### 7. Verify and report

- Type check, lint, format and the test suite at the same pass and fail counts
  as the base branch. Check failures against the base before blaming the
  change.
- One final Rust build, then `scripts/real-binary/run.sh <binary> probe` and,
  if the app can reach its main screen in a fresh profile, `measure`.
- Write a dated benchmark file with before and after tables: painted p50 and
  commits per interaction, components rendered from `attrib`, fps per
  rendering path from the real binary. State the machine, window size, device
  pixel ratio and load.
- Report every behaviour change, what was not covered, and what could not be
  tested on this hardware (for example GPU paths on other vendors' drivers).

## Process traps

These cost hours in the original project. Read them once.

- **Restricted ports.** WebKit refuses to load some ports (4190, 6000,
  6665 to 6669, 10080 and others) and shows a blank page with no error in the
  scenario. `rig.sh` rejects them. Symptom elsewhere: `ready` never true.
- **Inspector timing.** A WebKit inspector socket opened before the webview
  exists gets no target. Wait about 5 s after launch. `run.sh` does.
- **Generated files.** Running a Tauri debug binary can rewrite generated
  bindings (tauri-specta and similar) in the source tree. Check `git status`
  after every real-binary run and restore or reformat them.
- **Disk.** A debug build of a Tauri app is several gigabytes. Check free
  space first, build with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`, and
  use one target directory.
- **Load.** Other builds on the machine inflate timings by 30 to 100 percent.
  Run one rig pass at a time and note the load average next to the numbers.
- **`pkill -f` matches its own shell.** Killing a server by a pattern that
  also appears in the command line kills the command. Kill by PID or port.
- **Profiles.** Launch real binaries with isolated `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME` and `XDG_CACHE_HOME`. `run.sh` does this by default, so a
  test never touches the user's data.
- **Windows open on the real desktop** for the length of a run. Say so if the
  user is at the machine.

## Delegating

The work splits cleanly once the baseline exists. Give each agent its own git
worktree, the rig commands, the baseline output and one area: the renderer and
Rust side, navigation and data flow, overlays and CSS primitives, the app
shell. Tell each to commit after every verified step so a rate limit or crash
loses nothing, to keep a list of behaviour changes, and to report commit and
component counts rather than adjectives. Merge by cherry-pick, then re-run the
whole `measure` once on the merged build.

## Files

- `scripts/rig/` : the WebKitGTK rig. `README.md` there documents every
  command, variable and output field, and the scenario API.
- `scripts/real-binary/` : `run.sh` and `drive.mjs`, the same scenarios inside
  a real Tauri debug binary through the WebKit inspector.
- `assets/rig.app.template.js` : app config to copy and fill in.
- `assets/vite.profile.config.ts` : profiling build for Vite and React.
- `assets/linux_renderer.rs` : renderer selection and first-paint watchdog.
- `references/renderer.md` : rendering paths, measured numbers, integration.
- `references/traps.md` : the trap catalogue with detection and fixes.
- `examples/dora.rig.app.js` : a complete app config from a real project.
