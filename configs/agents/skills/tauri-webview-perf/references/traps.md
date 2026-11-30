# Trap catalogue

Each entry: what it costs, how it shows up in the rig, how to confirm it in the
source, and the fix. Costs are from a React 18, Radix, Tailwind 4 app with
about 5000 DOM nodes at 2560x1408 CSS pixels in WebKitGTK 2.54 under software
rendering. Treat them as orders of magnitude.

Entries marked "measured" were confirmed with the rig before and after the fix.
Entries marked "expected" follow from the same mechanisms but were not measured
in that project. Verify those before spending time on them.

## Contents

1. Root is last child
2. Scroll lock and body style writes
3. Focus selectors on ancestors
4. Exit animations keep it mounted
5. Effect cascades after navigation
6. URL writes through the router
7. Context used as a store
8. Unstable props into memoized hosts, hidden views that commit
9. No structural sharing on refetch
10. Measuring during render, Radix `useSize`
11. One overlay instance per row
12. Infinite animations and polling
13. Paint cost: filters, shadows, transitions
14. Smooth wheel scrolling under software rendering
15. IPC shape
16. WASM on the interaction path

---

## 1. Root is last child (measured)

**Cost.** 45 to 78 ms of style recalculation on every portal append and
removal. Every dialog, menu, popover, tooltip and toast pays it twice.

**Mechanism.** Tailwind 4 writes `space-x-*`, `space-y-*` and `divide-*` as
`:where(.space-y-2 > :not(:last-child))`. When the app root is the last child
of `body`, appending a portal after it changes the root's `:last-child` state.
WebKit then invalidates style for the root's entire subtree.

**Signature.** `timeline` shows one large `RecalculateStyles` right after the
click, with few or no components rendered in `attrib`.

**Confirm.** In the page: is `#root` (or the framework's root) the last
element child of `body` before an overlay opens? Then time
`document.body.appendChild(document.createElement('div'))` followed by a read
of `document.body.offsetHeight`.

**Fix.** Never let the root be the last child. Ship a portal container and a
hidden tail after the root in `index.html`, and portal every overlay into the
container instead of `body`:

```html
<div id="root"></div>
<div id="portals"></div>
<span id="body-tail" hidden></span>
```

Pass the container to every Radix `Portal` (`container={...}`), to toast
libraries and to anything else that appends to `body`. After the fix the same
append costs 1 to 2 ms.

## 2. Scroll lock and body style writes (measured)

**Cost.** 57 to 171 ms per open and per close.

**Mechanism.** Radix Dialog, AlertDialog, and modal Popover and menus use
`react-remove-scroll`. It injects a style element, sets `pointer-events: none`
on `body`, writes a scrollbar-gap variable and adds a class. Each write
invalidates inherited style for the whole document. Desktop apps whose shell
never scrolls gain nothing from it.

**Signature.** `RecalculateStyles` and `Layout` records on open and close whose
stacks, in the profiling build, name `RemoveScroll`, `SideCar` or
`styleSingleton`.

**Confirm.** `grep -rn "react-remove-scroll" node_modules/@radix-ui/*/package.json`
and check which primitives the app renders as modal.

**Fix.**
- Dialogs: render the Radix primitives with `modal={false}` and draw your own
  overlay element that covers the app and closes on pointer down. Keep the
  focus trap if needed with `FocusScope`, which is cheap.
- Menus, popovers, selects: `modal={false}`.
- Pin on `body` in CSS whatever those libraries would have set, so a stray
  write changes nothing: an explicit `pointer-events: auto` and the scrollbar
  gap variable at `0px`.

Behaviour change to report: anything rendered above the overlay (toasts) stays
clickable while a dialog is open.

## 3. Focus selectors on ancestors (measured)

**Cost.** 10 to 65 ms for every `focus()` and `blur()`, which means every
overlay open, every close, and every menu item the pointer crosses in a Radix
menu (items focus on hover).

**Mechanism.** WebKit decides what to restyle on a focus change from the class
of the compound selector that carries the pseudo-class. Selectors where it
cannot find one make it walk the subtree of every ancestor of the focused
element up to `html`:

- Tailwind's `group-focus-within:` compiles to
  `:where(.group):focus-within *`. WebKit does not look inside `:where()`.
- `:has(:focus-visible)` and `:has(:focus)` on containers.
- `:not(:focus-within)` on an ancestor, including in third-party CSS. Monaco
  ships one: `.workbench-hover-container:not(:focus-within).locked ...`.

**Signature.** `layout` lists `focus` and `blur` with multi-millisecond times.
`timeline` shows a `RecalculateStyles` after each focus move.

**Confirm.** In the page, time `el.focus(); el.blur()` on a deep element, then
search the built CSS for `focus-within` and `:has(:focus`.

**Fix.**
- Redefine the variant so the class is in the compound:
  `@custom-variant group-focus-within (&:is(.group:focus-within *));`
- Replace `:has(:focus-visible)` on containers with a class or data attribute
  the component sets from its own focus handlers.
- Delete third-party rules through the CSSOM after their stylesheet loads:
  walk `document.styleSheets`, match `selectorText`, call `deleteRule`. Wrap
  the `cssRules` access in try/catch because cross-origin sheets throw.

After the fix `focus()` and `blur()` cost 0 to 1 ms.

## 4. Exit animations keep it mounted (measured)

**Cost.** 250 to 350 ms before a closed overlay leaves the DOM, during which
it still intercepts hit testing, keeps its subtree alive and delays whatever
the close revealed. Under software rendering each animated frame also repaints.

**Mechanism.** Radix `Presence` waits for `animationend` before unmounting.
tw-animate-css style `animate-out` classes run 150 to 300 ms.

**Signature.** In `measure`, a close interaction has `sync` near 0 and `ready`
between 200 and 350 ms. In `attrib`, an unmount commit arrives that long after
the click.

**Fix.** Make exits instant and enters short for everything opened many times
a day. With Tailwind 4 and tw-animate-css, one theme override handles every
primitive: set `--animate-out: none` so Presence unmounts at once, and give
enters 100 ms of opacity and a small scale. Drop `filter: blur()` from enter
keyframes: it costs an offscreen pass per frame on the CPU. Menus need no
enter animation at all.

Behaviour change to report: overlays snap closed, collapsibles snap.

## 5. Effect cascades after navigation (measured)

**Cost.** A cached navigation took 10 commits, 4 of them rendering about 2850
components in total, where 1 commit of 270 components was enough.

**Mechanism.** The selection changes, then effects react to it one at a time:
`useEffect` sets loading state, another reads the cache and sets data, another
resets scroll and selection, another writes the URL. Each `setState` in an
effect is another commit of the same subtree.

**Signature.** `attrib` shows several rendering commits within 60 ms of the
click, with the same roots, the first cheap and the later ones large.
`measure` shows `commits` far above 2.

**Fix.**
- Derive during render what can be derived: read the cache for the new key in
  the render that received the key, not in an effect after it.
- Reset state by keying the subtree, or by a render-time "previous key"
  comparison, not by effects.
- Move loading flags that only a leaf displays into a small external store
  that only the leaf subscribes to.
- Batch what must be state into one update in the event handler.
- Pin the result with a render-count test: one commit per cached navigation.

## 6. URL writes through the router (measured)

**Cost.** One extra commit of the whole routed tree per write, and a second
when the read side sets state from it.

**Mechanism.** `useSearchParams`, nuqs and similar route every write through
the router's state, so every consumer of the location re-renders. Apps that
mirror selection, focused cell or open panel in the URL write on every click.

**Signature.** `attrib` roots include the router provider or a URL-sync
component, shortly after the commit that did the real work.

**Fix.** Write with `history.replaceState` directly, coalesced and scheduled
after the interaction has painted. Read on demand from `location` (plus the
not-yet-flushed pending values) instead of subscribing. Keep the router for
real route changes only. WebKit throws when `replaceState` is called too
often, so coalescing is required, not optional.

## 7. Context used as a store (measured)

**Cost.** Every consumer re-renders on every field change. A context that
holds a counter, a list and a flag re-rendered several hundred components when
only the counter moved.

**Signature.** `attrib` top lists show many unrelated components in one commit
and the root is a provider.

**Fix.** Move the state into a module-level store with
`useSyncExternalStore` and selectors that return primitives or references kept
in the state. Run side effects that follow that state (timers, backend
subscriptions) outside React, driven by store subscriptions, so pointing them
somewhere else renders nothing. Make the patch function skip notification when
every field already holds the given value.

## 8. Unstable props into memoized hosts, hidden views that commit (measured)

**Cost.** A view switch rendered about 1500 components where about 700 were
needed. A hidden view kept committing on every change in the visible one.

**Signature.** `attrib` shows memoized components in the top list of commits
that should not concern them, or hosts of hidden views among the roots.

**Fix.** Give each view a memoized host that subscribes to the store itself
with narrow selectors and receives no props that change identity. Pass
handlers through a stable ref or define them in the host. A hidden view that
stays mounted must not subscribe to state that only matters when visible:
gate its selectors on visibility.

## 9. No structural sharing on refetch (measured)

**Cost.** A background refresh that returned identical data caused 3 commits
and re-rendered every row.

**Signature.** `attrib` on an idle app shows periodic commits with row
components in the top list.

**Fix.** Reconcile incoming data against the current data before storing it:
keep the old row object when its fields are equal, keep the old array when
every row was kept, and skip the store write when nothing changed. Then
`memo` on rows does its job. TanStack Query does this for JSON by default.
Hand-written caches usually do not.

## 10. Measuring during render, Radix `useSize` (measured)

**Cost.** 55 to 65 ms of forced synchronous layout per navigation.

**Mechanism.** Reading `scrollWidth`, `offsetWidth` or
`getBoundingClientRect` in render, layout effects or ref callbacks forces
layout of everything dirtied by the commit in progress. Common sources:
"is this text truncated" checks for tooltips, auto-sizing columns, and Radix
`useSize` inside Checkbox, Switch and RadioGroup (they render a hidden
`BubbleInput` sized to the control). A list with a checkbox per row pays for
every row.

**Signature.** `layout` lists the call with a stack. `timeline` marks the
`Layout` record `FORCED`.

**Fix.**
- Measure on demand: check truncation in `pointerenter`, not on render.
- Replace Radix Checkbox in dense lists with a plain
  `<button role="checkbox" aria-checked>`. It loses native form participation
  (`name`, `value`, `form`), so keep Radix where a checkbox sits in a real
  form.
- Batch reads before writes when measurement is unavoidable.

## 11. One overlay instance per row (measured)

**Cost.** A Radix Tooltip costs about a dozen components and a ref update on
every render of its trigger. A ContextMenu or DropdownMenu per row multiplies
that by the row count on every list render.

**Signature.** `attrib` top lists full of `Tooltip`, `Popper`, `Slot`,
`ContextMenu` with counts equal to the number of rows.

**Fix.** Mount the tooltip only after the pointer first enters its trigger.
Render one shared menu for the whole list and open it with the row as its
subject. Opening a menu then renders the menu, not the list.

## 12. Infinite animations and polling (measured)

**Cost.** Under software rendering an infinite CSS animation repaints its
layer every frame on the main thread, forever. A pulsing status dot or a
looping hint lowers every other frame rate in the app. Timers that set state
cause idle commits.

**Signature.** `timeline idle` shows `Paint` or `Composite` records while
nothing happens. `attrib` with no interaction shows commits. Idle fps in
`measure` sits below the display rate.

**Confirm.** `document.getAnimations().filter((a) => a.effect.getTiming().iterations === Infinity)`.

**Fix.** Give decorative loops a finite iteration count or run them once.
Stop spinners when their content is hidden. Remove polling that exists only in
mock or dev mode. Replace polling with events where the backend can emit them.

## 13. Paint cost: filters, shadows, transitions (measured for backdrop-filter and hover transitions, expected for the rest)

**Cost.** `backdrop-filter` forces a readback and blur of everything behind
the element on each frame that changes underneath it. Under software rendering
that is tens of milliseconds for a full-window overlay.

**Signature.** `timeline` shows `Paint` records with a full-window clip for a
change that touched a small area.

**Fix.** Use a solid or translucent background instead of `backdrop-filter`.
Keep blurred shadows small on elements that move or scroll. Replace
`transition: all` with the properties that change. Remove hover transitions on
rows of large lists: crossing fifty rows starts fifty transitions.

## 14. Smooth wheel scrolling under software rendering (measured)

**Cost.** Each wheel notch plays an animation whose every frame repaints the
scrolled area on the CPU. The first movement is delayed and the scroll looks
choppy.

**Signature.** `rig.sh wheel` reports a long `notchToScroll` and a low fps.
Compare with `RIG_SMOOTH=0`.

**Fix.** Turn off `enable_smooth_scrolling` in the WebKit settings when the
software path is active. `assets/linux_renderer.rs` does this in
`tune_webview`. Leave it on for GPU paths.

## 15. IPC shape (measured)

**Cost.** A table read that started a query with one command and polled for
the result with another took two or more round trips and a timer delay per
read.

**Signature.** `sync` is small, `ready` is large and steady in the real
binary, and the frontend is waiting on `invoke`. In the mock-mode rig this is
invisible, so check the adapter code and count `invoke` calls per user action.

**Fix.**
- One command per user action that returns the result.
- Keep slow work off the thread that replies to IPC so other commands stay
  responsive, but await it in the same command.
- Share large immutable state with `Arc` instead of cloning it per call
  (serde needs the `rc` feature to serialize an `Arc`).
- Load the one record a command needs, not the whole collection.
- Cache derived secrets and keys in a `OnceLock` rather than reading the
  keyring per call.
- Keep connection pools warm for a few minutes instead of reconnecting.

## 16. WASM on the interaction path (expected)

Not measured in the source project, which had no WASM. The same method
applies: `timeline` attributes JS self time to the calling function, and a
large `sync` with self time inside a glue function points here.

What to check first:
- Calls into WASM per keystroke or per pointer move that copy large strings or
  buffers across the boundary. Batch them or pass views.
- Synchronous instantiation or compilation at startup. Use streaming
  instantiation and defer modules the first screen does not need.
- Work that belongs in a worker running on the main thread.

Measure before and after like any other entry. WebKit's WASM tiers differ from
V8's, so Chromium numbers say little here either.
