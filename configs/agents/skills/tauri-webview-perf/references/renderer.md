# Rendering paths on Linux

WebKitGTK reads its rendering configuration from environment variables once,
when GTK starts. Whatever the app wants must be in the environment before any
GTK or thread code runs.

## The three paths

| Path | Environment | What happens |
| --- | --- | --- |
| Software | `GDK_BACKEND=x11` `WEBKIT_DISABLE_DMABUF_RENDERER=1` | WebKit rasterizes and composites on the CPU. Works everywhere. Every animated frame repaints its damaged area on the main thread. |
| GPU, shared memory | `GDK_BACKEND=x11` `WEBKIT_DMABUF_RENDERER_FORCE_SHM=1` | GPU compositing, finished frames copied back through shared memory. Avoids the GBM buffer allocation that fails on NVIDIA. Costs one full-frame copy per frame. |
| GPU, native Wayland | `GDK_BACKEND=wayland,x11` (plus `__NV_DISABLE_EXPLICIT_SYNC=1` on NVIDIA) | GPU compositing, frames shared as DMA-BUFs with no copy. |

Many Tauri apps set `WEBKIT_DISABLE_DMABUF_RENDERER=1` and `GDK_BACKEND=x11`
unconditionally because of blank-window reports on NVIDIA. That is the
software path for every user. Search the Rust entry point and any launcher
script for those variables first.

## Measured

Real debug binary, NVIDIA RTX 3060 Ti, KDE Plasma Wayland, window maximized at
3840x2160, frames per second:

| Path | Idle | Transform animation | Opacity animation | Scroll |
| --- | ---: | ---: | ---: | ---: |
| Software | 60.0 | 19.2 | 19.8 | 27.3 |
| GPU, shared memory | 24.0 | 24.0 | 24.0 | 24.0 |
| GPU, native Wayland | 50.7 | 45.5 | 43.2 | 46.2 |

In a later run at a device pixel ratio of 1 the Wayland path held 60 on all four.

What this shows:

- Software is fine when nothing moves and collapses when anything does.
- The shared memory path is limited by the copy, so its rate depends on window
  size and not on content. At 2560x1440 it held the display rate. At 4K it is
  worse than software even at idle. Choose it only for displays up to about
  2560x1600.
- Native Wayland wins wherever it is available.

These numbers are from one vendor's driver. GPU paths on Mesa (Intel, AMD)
were not tested. They are generally less troublesome than NVIDIA, but say so
in the report rather than assuming.

## NVIDIA specifics

- The default DMA-BUF renderer on X11 fails to allocate GBM buffers and shows
  a blank window. That is the origin of the software workaround.
- On native Wayland, explicit sync can produce protocol errors (`error 71`).
  `__NV_DISABLE_EXPLICIT_SYNC=1` avoids them.
- WebKitGTK falls back to a 60 Hz timer for vblank when the DRM vblank ioctl
  is unavailable, which is the case on NVIDIA. 60 fps is the ceiling there
  whatever the monitor's refresh rate. Do not promise 144.

## Policy that shipped

`assets/linux_renderer.rs` implements this order:

1. The user set the app's renderer variable: obey it.
2. The user set `WEBKIT_DISABLE_DMABUF_RENDERER`: leave everything alone.
3. Flatpak, Snap or AppImage: software. GPU access varies too much there.
4. A GPU launch of this app version never painted: software.
5. Wayland session, or `GDK_BACKEND` selects Wayland: native Wayland, on
   probation.
6. X11 with the largest display at most 2560x1600: shared memory, on
   probation.
7. Otherwise software.

"On probation" means a watchdog is armed. The frontend emits an event after
its first painted frame. If the event does not arrive in 20 s, the app records
the failure with its version and restarts itself on the software path. One
unconfirmed launch is forgiven, because quitting during boot looks the same as
a failed launch. The failure marker is ignored after an update, so a fixed
driver or WebKit gets another chance.

## Installing the module

1. Copy `assets/linux_renderer.rs` into the Tauri crate's `src/`. Set the
   three constants at the top: `RENDERER_ENV` (for example `MYAPP_RENDERER`),
   `MANAGED_ENV` (`MYAPP_RENDERER_MANAGED`) and `STATE_DIR` (the app's folder
   under the user config directory).
2. Declare it in `lib.rs`: `#[cfg(target_os = "linux")] pub mod linux_renderer;`
3. Call it first in `main()`, before the Tauri builder, any thread, any async
   runtime and any logging setup. It mutates the environment, which is only
   sound while the process is single threaded:

   ```rust
   #[cfg(target_os = "linux")]
   app_lib::linux_renderer::configure();
   ```

4. After logging is initialised, call `linux_renderer::log_decision()`.
5. In `setup`, listen for the first paint and arm the watchdog:

   ```rust
   #[cfg(target_os = "linux")]
   {
       use tauri::Listener;
       app.listen(linux_renderer::FIRST_PAINT_EVENT, |_| {
           linux_renderer::confirm_first_paint()
       });
       linux_renderer::watch_first_paint(app.handle().clone());
   }
   ```

6. After the main window exists, call `linux_renderer::tune_webview(&window)`.
   It turns off animated wheel scrolling when the software path is active.
7. In the frontend, after the app has painted (two animation frames after the
   first render), emit the event:

   ```ts
   import { emit } from '@tauri-apps/api/event'
   requestAnimationFrame(() => requestAnimationFrame(() => void emit('renderer-ready')))
   ```

8. Cargo: `dirs` and `log` as normal dependencies, and for Linux only
   `webkit2gtk = "2.0"` under `[target.'cfg(target_os = "linux")'.dependencies]`
   (match the version Tauri's `wry` already pulls in, see `Cargo.lock`).
9. Remove any existing unconditional `set_var` of `GDK_BACKEND` or
   `WEBKIT_DISABLE_DMABUF_RENDERER`.
10. Run the module's unit tests (`cargo test linux_renderer`). They cover the
    policy and the marker files and need no display.

The watchdog does not run in debug builds, so a slow dev start is never
mistaken for a failed launch.

## Verifying on the real binary

```bash
scripts/real-binary/run.sh target/debug/app probe                         # the app's own choice
scripts/real-binary/run.sh target/debug/app probe MYAPP_RENDERER=software
scripts/real-binary/run.sh target/debug/app probe MYAPP_RENDERER=gpu
RIG_MAXIMIZE=1 scripts/real-binary/run.sh target/debug/app probe          # at full window size
```

`run.sh` prints the app's log lines that mention the renderer. Check that the
logged path matches what was requested and that the window is not blank: take
a screenshot of each path once. A blank window still reports frame rates.

To test the watchdog, temporarily stop the frontend from emitting the event
and shorten the timeout in a release-profile build, then confirm the restart
and the software path on the next launch. Restore both afterwards.

## Known limits

- The variables the module sets are inherited by child processes the app
  spawns. Clear them when spawning other GUI programs if that matters.
- Document the override variable for users, with the log line that names the
  path in use.
