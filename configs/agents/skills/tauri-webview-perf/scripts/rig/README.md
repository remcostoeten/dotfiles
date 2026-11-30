# WebKitGTK rig

Loads a URL in a bare WebKitGTK 4.1 window, the engine Tauri uses on Linux,
injects a small kit and an app config at document start, and measures
interactions there. It needs a static build of the frontend and no Rust build.

Requirements: Linux with a display, Python 3 with PyGObject, the GTK 3 and
WebKit2 4.1 typelibs, and Bun (for `timeline`).

## Commands

    rig.sh doctor                          engine version, session, displays, NVIDIA check
    rig.sh serve <dir> <port>              static server with caching off
    rig.sh probe  <url>                    synthetic frame pacing: idle, transform, opacity, scroll
    rig.sh matrix <url>                    probe under software, gpu and wayland
    rig.sh measure  <url> [only]           click-to-paint timings and frame pacing per interaction
    rig.sh attrib   <url> [only]           React commits per interaction, by component
    rig.sh layout   <url> [only]           DOM calls that force a slow synchronous layout
    rig.sh timeline <url> <names>          WebKit's own timeline and sampled JS self time
    rig.sh wheel    <url> [scroll]         real wheel notches on a scroller

`<url>` is the full page URL, query string included. `probe` and `matrix` need
no app config. Everything else reads the config from `RIG_APP`, by default
`./rig.app.js`.

`measure` and `wheel` want the production build. `attrib`, `layout` and
`timeline` want the profiling build: unminified, with `react-dom` aliased to
`react-dom/profiling`.

`only` is a comma separated list of interaction and scroll names from the
config, plus `idle` for `measure`. `timeline` names are interaction names,
`scroll:<name>`, `idle` or `custom`.

    export RIG_APP=$PWD/rig.app.js
    rig.sh serve dist 4184 &
    rig.sh serve dist-profile 4186 &
    rig.sh measure  http://127.0.0.1:4184/ openPage,listScroll
    rig.sh attrib   http://127.0.0.1:4186/ openPage
    rig.sh timeline http://127.0.0.1:4186/ openPage,scroll:listScroll

| Variable | Meaning |
| --- | --- |
| `RIG_APP` | Path to the app config. |
| `RIG_W`, `RIG_H` | Window size. Default 2560x1440. Use the user's real size. |
| `RIG_MODE` | `software` (default: X11, CPU), `gpu` (X11, GPU through shared memory) or `wayland` (native Wayland, GPU). |
| `RIG_SMOOTH` | `0` turns off WebKit's animated wheel scrolling. |
| `RIG_SCENARIO` | Replacement scenario file for `measure`, `attrib` or `layout`. |
| `RIG_CONSOLE` | `1` prints the page's console to stdout. |
| `RIG_TIMEOUT_MS` | Kills a run after this long. Default 240000. |
| `INSPECTOR_PORT` | Port for `timeline`. Default 9333. |
| `RIG_MIN_MS` | Shortest style, layout, paint or composite record `timeline` lists. Default 4. |
| `RIG_REPEAT` | Profiled repeats per name in `timeline`. Default 2. |

`timeline custom` profiles any expression:

    RIG_SETUP="<js run once first>" RIG_ACTION="<js to profile>" \
    RIG_RESET="<js run after each repeat>" RIG_WAIT=800 \
    rig.sh timeline http://127.0.0.1:4186/ custom

## Reading the output

`measure` reports, per interaction, p50 and p95 in milliseconds:

- `sync`: how long the action blocked the main thread.
- `ready`: until `done` was true, meaning the DOM showed the result.
- `painted`: two animation frames after that. This is what a user waits for.
- `worstGap`: the longest gap between animation frames while it settled.
- `commits`: React commits in the window, empty ones included.
- `TIMEOUTS n`: `done` never became true in n samples. The numbers for that
  row are meaningless until the config is fixed.

Scrolls and `probe` rows report fps and frame gap p50, p95 and max.

`attrib` lists each commit that rendered components: time after the action,
render time, how many components rendered, the components the render started
from and those with the most self time. `(mN)` means N of them mounted.
WebKit's clock has 1 ms resolution, so trust counts over small durations.

`layout` lists calls such as `offsetWidth`, `scrollWidth`, `focus` or
`getBoundingClientRect` that took 3 ms or more because they forced style and
layout, with the calling stack, and totals per call name.

`timeline` prints self time per record type, the individual style, layout,
paint and composite records with the painted area, and the JS functions with
the most sampled self time. A record marked FORCED ran synchronously inside
script.

`wheel` reports how long a wheel notch takes to move the scroller and the
frame pacing while it scrolls.

## The app config

A plain script, injected at document start after the kit and before the app's
own code. Top-level statements run before the app boots: set storage flags,
fixture switches and dismissed-onboarding markers there. Then assign
`window.__rigApp`:

    window.__rigApp = {
        ready: (rig) => boolean,
        interactions: {
            name: {
                setup:  async (rig) => {},                  once, before the samples
                before: async (rig, index) => context,      before each sample
                action: (rig, context, index) => {},        timed, must be synchronous
                done:   (rig, context, index) => boolean,   the DOM shows the result
                after:  async (rig, context, index) => {},  restore state
                samples: 8, warmup: 1, watchMs: 450, timeoutMs: 5000
            }
        },
        scrolls: {
            name: { setup: async (rig) => {}, target: (rig) => Element, speed: 0.9, ms: 2500 }
        }
    }

`rig` offers `click(target)`, `press(target)` (full pointer event sequence,
which Radix menus need), `key(name, options)`, `text(selector)`,
`byText(selector, label)`, `isVisible(selector)`, `waitFor(test, timeoutMs)`,
`sleep(ms)`, `settle()` (two animation frames), `frames(ms, perFrame)`,
`interaction(action, done, watchMs)` and `scrollerOf(node)`.

Guidelines:

- `done` should observe the result, not the cause: the new content's text, the
  dialog node, the editor being visible. Compare against a value captured in
  `before` when the target node is reused.
- Alternate between two targets using `index` so each sample changes
  something.
- Model open and close as two interactions. The close's `before` opens, the
  open's `after` closes.
- Prime caches in `setup` when measuring the cached path, and measure the
  uncached path as a separate interaction.

A scenario file is a script that declares `async function run()`, assigns it
to `window.__rigScenario` and returns a JSON string. `RIG_SCENARIO` swaps one
in for anything the config cannot express.

## Inside a real Tauri binary

`../real-binary/run.sh <binary> <probe|measure|attrib|layout> [ENV=VAL ...]`
starts a debug build with the WebKit inspector enabled and an isolated
profile, installs the kit and the config as a bootstrap script, reloads the
page and runs the same scenario. Variables: `RIG_APP`, `RIG_ONLY`,
`RIG_MAXIMIZE=1`, `RIG_REAL_PROFILE=1` (use the user's real profile),
`RIG_BOOT_WAIT` (seconds before connecting, default 5), `INSPECTOR_PORT`.

The inspector exists only in debug builds or builds with Tauri's `devtools`
feature. `attrib` in a real binary needs the frontend built with the profiling
config, otherwise component names are minified.

## Caveats

- Windows open on the real desktop for the length of a run.
- Timings move with machine load. Commit counts, component counts, record
  counts and painted areas do not, so compare those first.
- A mock backend has its own latency. Anything that reaches it has that floor.
- WebKit refuses some ports (4190, 6000, 6665 to 6669, 10080 and others).
  `rig.sh` rejects those URLs up front.
- On NVIDIA drivers WebKitGTK paces frames with a 60 Hz timer. 60 fps is the
  ceiling there whatever the monitor does.
- Commit counting relies on the React DevTools global hook, so it works for
  React. For other frameworks `commits` stays 0 and `attrib` is empty. Timings,
  `layout`, `timeline`, `wheel` and `probe` work for any frontend.
