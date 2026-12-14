---
name: animated-line-art
description: "Design and build animated line-art SVG illustrations for landing pages and product sites, in the style of Dovetail's security cards and Linear/Vercel feature art: thin monochrome strokes, dashed construction lines, one accent colour, technical labels with leader lines, depth layers with parallax, a draw-in on first view, small looping stories that explain a claim, an ink hover where the mouse draws the lines it passes, and larger stages that act out a multi-step flow. Use this whenever someone wants illustrations, spot art, card art, feature icons that are more than icons, \"Dovetail style\" or \"Mobbin inspiration\" visuals, animated SVGs for a privacy, security, features, how-it-works or pricing section, a hover where the lines fill in from the mouse, or says existing card art is too simple, not immersive, needs depth or should \"draw itself in\", even if they never say SVG or line art."
---

# Animated line art

Build SVG scenes that read as precise technical drawings and act out one claim each. The reference implementation is the Kiekje landing, where every section below the hero is drawn this way (the hero itself kept its recorded desktop demo): four standalone step cards for how it works, three panels for capture, editor and gallery, an overlay scene that plays whatever shortcut row is under the pointer, four backend cards for desktops (one per capture path plus the runtime probe) and four privacy cards. Its code is in `references/`; read it when you need a concrete pattern, and copy from it freely. The shared runtime (`arm`, `float`, `ink`, `hot`, `follow`) lives in `references/line-art.ts` and the drawing primitives (`Art`, `useDrawn`, `useFollow`, `Hot`, `On`, `Backdrop`, `Label`, `Lead`, `Dim`, `Shadow`, `Screen`, `Win`, `Doc`, `Clip`, `Cloud`, `Handles`, `Loupe`, `Cursor`) in `references/kiekje-art.tsx`; both are meant to be dropped into a project as is. The first version of the site (four privacy cards and a how-it-works stage) is kept under `references/v1/` because the card grid and stage patterns below come from it.

What separates good results from bad ones here is mostly judgment, not code: each scene needs one strong metaphor, a clear back-to-front structure and motion that tells a story. The rules below come from a long round of feedback on the Kiekje cards and the stage, including the versions that were rejected.

## Workflow

1. **Read the claims.** List the cards (or the steps) and the one sentence each must prove. Write the metaphor for each before drawing anything (see "Concepts").
2. **Pick the layout and output.** Cards: two side by side, three in one row, four in a 2 by 2 grid, five or more in rows of three. A multi-step section gets one stage next to its step list (see "Stages"). Output to match the project: React components plus CSS (the Kiekje references) with `references/line-art.ts` copied in as a shared helper, or a standalone page from `assets/starter.html`. Keep the project's tokens (accent, faint, muted, raised background, ease curves) instead of inventing colours.
3. **Draw the static scene** back to front, on a 240 by 160 viewBox for a card and 480 by 300 for a stage. Check it as a still before animating; a scene that is weak when frozen does not get better by moving.
4. **Add the draw-in, then the loops or step timelines, then depth, then the ink hover.** In that order, verifying each with screenshots.
5. **Verify** with `scripts/freeze-shots.mjs` at several moments and `scripts/hover-shots.mjs` for the ink, on desktop and phone width, with no console errors.

## Concepts

One scene, one metaphor, one story. The story is a short timeline (3 to 10 s) where something tries, happens or is stopped, then resets.

Good metaphors from the reference:

- No telemetry: a laptop under a glass dome; packets fly up, hit the inside of the dome and ripple. Containment you can see.
- Update check off, at most once a day: a 24-hour dial; each time the hand passes the top, a request travels along a curve to a server and an accent reply comes back; one cell in a week strip lights.
- Upload off, file renamed: a cable from a file to a plug; the plug slides toward a dashed "this machine" boundary, the boundary and a lock flash accent, the plug bounces back. A name tag crossfades from `IMG_0412.png` to `a7f3.png`.
- Text stays local: a window of text inside a dashed computer boundary; a selection is drawn, handles appear, a scan line passes, word boxes light, a dot hops to a clipboard, lines appear, a check mark.
- Exploded view (built for the hero, kept as a reference): five sheared planes stacked upward, your screen, the raw frame, the selection, the annotations and the outputs, with a dashed construction line through their front corners, a leader label per plane and a bead that climbs the stack and flashes each plane as it passes. One drawing that explains the whole product.
- Stations on a track (tried for how it works, rejected): the four steps as scenes along one dashed track with a bead travelling between them. The user wanted the steps disconnected, each its own card with its own loop, and no parallax or ink on them (`float={false}` and `ink={false}` on `Art`). Kept under `references/v1/kiekje-how-strip-art.tsx`.
- Legend with callouts (privacy): one wide scene inside a dashed "this machine" boundary with numbered circles at the four claims, and a numbered list beside it. Numbers connect text to drawing without leader lines across the page.
- Reactive scene (keys): not a drawing of a keyboard (tried, rejected as generic) but one overlay scene with a hidden actor group per shortcut. Hovering or focusing a row sets `data-demo` on the surface and CSS shows and animates that group: Print lifts the frame, Enter flashes the region and shows the toast, R draws a box with the `pathLength="1"` dash trick, N pops numbered steps, Ctrl+Z shows a shape and takes it back. Pressing the real key while a row is focused plays the same demo.
- How it works (stage): three triggers on the left (a key cap, a tray bar, a terminal line) with dashed leaders into one instance box; two monitors on a desk in the middle; clipboard, file and gallery on the right. Each step sends an accent bead along the leaders, lifts a dashed frame off the monitors, drags a selection open with a loupe, then flies a dashed copy to the destinations.

What got rejected, so avoid it:

- **Scattered pieces.** A file, an arrow, a boom gate and a cloud placed around each other read as clutter. Compose around one subject with a clear left-to-right or bottom-to-top reading line.
- **Single icons.** A laptop in a circle is an icon, not a scene. Users asked for "more extensive" three times; plan for depth from the start.
- **Motion without meaning.** A pulse that says nothing is noise. Every loop should map to a word in the claim.
- **Rebuilding the product UI.** A mocked desktop with real-looking windows next to line-art cards looks like two sites. Once the site is in this style, every section's art is line art, including the big how-it-works piece.

## Visual system

All values are in viewBox units, so they scale with the card or stage.

- **Strokes:** `stroke-width: 1.05`, round caps and joins, `fill: none`, `stroke: currentColor` with the SVG coloured in the faint text colour. Hover does not recolour the drawing; the ink pass (below) draws over it instead.
- **Tones:** three levels only. `fine` (currentColor at 55%) for secondary lines, default for structure, `lit` (muted) for the thing in focus. One accent colour, used for the element that acts or matters: the scan line, the handles, the lock when it closes, a reply dot. If more than a few accent strokes are visible at once, it is too much.
- **Dashed construction lines:** `stroke-dasharray: 3 4` for boundaries, orbits, meridians, guides. They do most of the "technical drawing" work.
- **Faces:** shapes that sit in front get `fill` set to the card background so they hide what is behind them. This is how a dome hides the back half of an orbit. Draw the back half of a ring before the subject and the front half after it.
- **Perspective:** fake 3D with ellipses (platforms, latitude rings, orbits tilted with `rotate(-8 cx cy)`), stacked offsets (file thickness, a stack of dashed cards) and rim ticks.
- **Labels:** monospace, 6.4 units, lowercase where the text allows, `fill: currentColor`, no stroke. Use real values (`api.github.com`, `~/Pictures/Kiekje`, `0 requests sent`, `$ kiekje capture`). Connect to the subject with a thin leader line ending in a horizontal underline below the text. Budget about 3.84 units per character, so a 16-character label needs about 62 units of free space. Keep labels inside any dashed boundary they belong to, never let a leader line cross label text, and keep the label at least 4 units from moving parts.
- **Stroke weights:** 1.05 for almost everything. A `thick` variant around 1.8 is fine for one handle or knob per scene; beads use 2.4.
- **Backdrop:** a dot grid via `<pattern>` faded with a radial mask, four crop marks in the corners, a soft accent glow behind the subject (radial gradient, about 11% at the centre) and a dark radial shadow under it.
- **Stage frame:** a stage sits in a bordered, rounded box on the raised background with `overflow: hidden`, the SVG at full width with no padding. The box is the hover surface for parallax and ink.

## Motion

Only `transform`, `opacity` and `stroke-dashoffset`. All loops and step timelines are CSS keyframes; JavaScript only measures paths, toggles states, drives parallax and paints the ink.

### Draw-in on first view

When the art first scrolls into view:

1. Solid strokes draw: JS measures each with `getTotalLength()`, stores it as `--kk-len` on the element, CSS sets `stroke-dasharray` and `stroke-dashoffset` to it and animates the offset to 0. A per-element `--kk-step` delay (index times about 14 ms, capped at 420 ms; a stage with hundreds of strokes uses 6 ms capped at 900 ms) makes the drawing build in order. Measuring per element matters: one fixed dash length makes short strokes finish instantly.
2. Dashed elements fade in after about 0.7 s (you cannot draw a dashed line with the dash trick).
3. A `late` group holds everything that loops, labels and accent pieces; it fades in last, about 1.5 s in.

Stagger cards by about 120 ms, and count the per-stroke `--kk-step` per card, not across the whole grid, or every stroke after the first card hits the cap and appears at once.

The draw-in and live rules hang off one container class (`.kk-drawn` in the reference, `.cards` in the starter) so a card grid and a stage share them. `arm(node)` from `references/line-art.ts` measures every `.kk-art` under the node and sets `data-draw="ready"`; an IntersectionObserver sets `"on"` the first time it is in view. Never arm in server markup. Gate the loops the same way: `.kk-drawn:not([data-live]) .kk-art * { animation: none }`, with JS setting `data-live` to `"false"` on start and to `"true"` while in view. Without JS (and under reduced motion) the scene then renders from the base styles, so make the base styles the meaningful still: every story element visible in its "after" state (the lock closed, the tag renamed, the check mark shown), not frame 0 of the loop where most pieces are transparent.

The stroke selector is `:is(path, line, rect, circle, ellipse):not(.kk-art-dash, .kk-art-late *, .kk-ink, defs *)`. The `.kk-ink` exclusion matters: the ink pass clones every solid stroke, and a clone that also draws in flashes on first view.

### Loops

- Give pieces of one story the same duration and express their beats as percentages of it, so they stay in sync (the hand at the top at 0%, the request leaving at 0 to 10%, the reply returning at 14 to 24%).
- For motion along a curve, sample the curve at 6 or so points and write them as `translate()` keyframe stops. Avoid `offset-path` on SVG children and SMIL; their support and timing are unreliable.
- Use `transform-box: view-box` with `transform-origin` in viewBox units for rotations and scales around a point, and `transform-box: fill-box` with `transform-origin: 0 50%` for left-to-right reveals with `scaleX`.
- Per-element offsets can go in custom properties used inside keyframes (`translate(var(--dx), var(--dy))`).
- **Beads:** dots travelling along any path are the same path with `stroke-dasharray: 0.01 34.99`, round caps, a thicker stroke and an animated `stroke-dashoffset` (a multiple of the period, so the loop is seamless). On a stage a single travelling dot is simpler as a filled accent circle moved with sampled `translate()` stops.
- **Hatching:** a thick stroke with short dashes and `stroke-linecap: butt` along an arc gives a hatched band (the night half of a dial).
- Loops run only while the grid is in view (`animation-play-state` driven by an IntersectionObserver).
- Put a loop on an element in the `late` group or on a wrapping `<g>`, never on a solid shape that also draws in: the draw-in rule sets `animation` on solid shapes and overrides your loop.

### Stages: one scene, several steps

A how-it-works section is one scene next to a step list, not one card per step. The list owns the timing; the scene reacts to it. See `references/v1/kiekje-steps.tsx`, `kiekje-step-art.tsx` and `kiekje-steps.css`; the current site uses four standalone cards instead, see `references/kiekje-how-art.tsx`.

- The list component holds `active`, advances on the progress bar's `animationend`, pins on hover with a fine pointer and resumes from where it was when the pointer leaves. It passes the step id down as `data-step` on the stage box (plus `data-source` when one step has variants, such as which trigger fired) and the step length as `--kk-play` on the container.
- Every step's keyframes run for `var(--kk-play)` with `both` fill and express their beats as percentages, so one length change retimes the whole step. Selectors are `[data-step="select"] .kk-x-region { animation: kk-x-grow var(--kk-play) both }`.
- Two kinds of actors. `.kk-x-act` pieces (beads, flashes, a cursor, a loupe, a flying copy) are hidden by default (`opacity: 0`) and only appear inside their step's keyframes. `.kk-x-keep` pieces (the lifted frame, the selection, the lit destinations, the toast) are visible in the base styles and stay on screen once their step has shown them; the first step fades them out with a short `kk-x-out` keyframe, so the loop resets cleanly.
- The base state is the finished scene (all `.kk-x-keep` visible, no actors), which is what no-JS and reduced motion get. Before JS enables the loop, pass `undefined` for the step so no `data-step` is set.
- Pause the bar (`animation-play-state: paused` under `data-motion="hold"`) when the section leaves the viewport, and gate the scene with `data-live` like any other art.
- Keep the stage's own depth modest (0.5 to 1.4) so parallax does not pull the frame off the monitors it lifts from.

### Ink hover

Hover does not change the drawing's colour. Instead the pointer inks it: strokes near the pointer draw in from the point nearest to it, the few closest short strokes turn accent, strokes the pointer has passed settle to a half tone, and everything recedes when the pointer leaves. It reads as tracing the drawing with a pen. `ink(svg, surface)` in `references/line-art.ts` does all of it; the starter has the same code without types.

How it works:

- A wide sheet (720 by 220) for the backend diagram was rejected as one big blurry asset with a weak loop: scaled to the container its strokes went soft and the single bead was too little story. Four 240 by 150 cards, each with its own loop and hotspots, replaced it. Prefer several small scenes at native scale over one wide one.
- At setup every solid stroke (the draw-in selector) is cloned with `cloneNode(false)`, stripped of class, id and inline style, given `.kk-ink` and `data-tone` (ink, fine, lit or mark from the original's tone class) and inserted right after the original. Each clone is sampled at up to 24 points in SVG space through `getScreenCTM()` so layers moved by parallax still match.
- A rAF loop runs only while hovered or while something is still visible. Each frame, strokes within reach of the pointer get an anchor at their nearest point and start drawing outward from it (closed shapes grow both ways from the anchor with a wrapped dash offset; open ones grow from the anchor toward both ends). The reach starts small and widens over the first 200 ms so entering a card does not light half of it at once.
- A stroke is full strength while the pointer is within reach, then settles toward 42% over about 0.7 s. On leave every stroke recedes over 0.7 s with a stagger by distance from the exit point, farthest last.
- The 3 closest strokes with a length up to 200 units get the accent; the cap keeps a huge monitor outline from turning orange.
- Colour comes from CSS, not JS: the clone's stroke is `color-mix(accent var(--kk-hot), color-mix(full var(--kk-lit), rest))`, and JS only writes the two percentages. `rest` is the tone's base colour, `full` is the ink colour, `color-mix(in srgb, var(--muted) 72%, var(--fg))`. The first version used the heading colour and was rejected as "too white"; keep the ink a step below the foreground.
- Clones get `fill: none !important`, `animation: none !important`, `pointer-events: none`, `visibility: hidden` until drawn, `stroke-width` matching the original. Fine clones get the same 55% transparency as fine strokes; mark clones rest on accent and brighten to the accent text colour.
- Mouse only: ignore `pointerType` other than `"mouse"`, and return early under reduced motion.

Variants that were tried and rejected: a plain radial reveal around the cursor (flat, reads as a flashlight), a lens that magnifies strokes under the cursor (gimmicky), a velocity-driven trail (unpredictable). The settling ink was chosen because strokes stay readable after the pointer moves on.

### Hotspots: the part under the pointer plays

Loops tell the story on their own; hotspots let the reader ask for one part of it. The user asked for "more interactivity, micro animations" after the loops and the ink were in, and this is what answered it.

- `Hot` renders an invisible hit rect (`.kk-art-hit`: no fill, no stroke, `pointer-events: all`, excluded from the draw-in and the ink) with `data-hot="name"`. Put the hits last in the scene so nothing paints over them.
- `hot(svg, surface)` in `line-art.ts` listens to `pointerover` and `pointerdown` on the svg, writes the hovered name to `data-hot` on the surface and gives every element whose `data-on` lists that name the `kk-on` class. Leaving the surface clears both. `Art` attaches it always.
- `On` wraps reactors: `<g data-on="print tray" class="kk-go-flash" style="--kk-wait: 820ms">`. Reactors sit at opacity 0 inside `.kk-art-late` (so they never draw in) and get opacity 1 with `kk-on`; the `go` variants add a one-shot animation that restarts each time the class comes back: `draw` (children carry `pathLength={1}`), `pop`, `flash` (in, dip, hold), `press` (a keycap sinks 1.5 units), `grow` (scaleX from the left), `bead` (a dot travels the `--kk-path` through `offset-path`, inside `@supports`) and `slot` (children with `--kk-i` show one after another, for a countdown). `wait` delays the shot so a chain reads in order: bead, then the flash where it lands, then the gate line.
- While `data-hot` is set, `.kk-x-act` actors and `.kk-x-loop` groups pause and hide, so the loop and the hover story never overlap. Mark a loop group `kk-x-loop` only when the hover story replaces it.
- Every hotspot also shows a caption in the same spot (top centre of the scene, or top left when a leader already uses the centre); the reader learns what the part is, not only that it reacts.
- Live tracking: `useFollow(handler)` returns a ref for a group and reports the pointer in user space; the select card draws the selection from a fixed anchor to the pointer with crosshair, handles, live dimension labels and a loupe with a readout, and the keys scene adds a loupe with coordinates over the frozen screen while no row is hovered. Render into a persistent `<On>` group and keep the label beside the loupe, flipping to the left near the right edge.
- Ink and hotspots do not mix: the ink's accent picks look like selections next to a hover story, so scenes with hotspots pass `ink={false}` (on the Kiekje page only the privacy cards keep the ink).

### Depth and parallax

- Wrap contiguous runs of elements in `<g class="kk-art-layer" data-depth="0.3 to 1.8">`, keeping document order so occlusion stays right. Background rings low, subject around 1, front orbit or plug highest.
- `float(svg, surface)` lerps toward a target and translates each layer by depth times a few units. Without a pointer the target drifts on slow sines; with a mouse over the surface it follows the pointer.
- Tilt the whole SVG with `perspective()` and `rotateX/Y` only while hovered, easing back to no transform. A permanent 3D transform rasterises the SVG and blurs the labels.
- Keep a label and its leader line in the same layer as the thing they point at, or the line visibly detaches.
- Stop the loop when the art leaves the viewport.
- The surface for both `float` and `ink` is the card (`svg.closest("li")`) or the stage box, so the pointer still counts over the card's text.

### Reduced motion

Default to a static finished scene under `prefers-reduced-motion: reduce`: no draw-in, no loops, no parallax, no ink. If the user explicitly wants motion for everyone, follow them and say what you changed.

## Pitfalls that cost time

- `vector-effect: non-scaling-stroke` changes dash lengths and breaks the draw-in; scale the stroke width instead.
- `pathLength="1"` makes dash arrays relative, which breaks the dashed construction lines. Measure with `getTotalLength()` instead.
- A global `.art * { fill: none }` overrides gradient and pattern fills; set those fills with an inline `style`.
- Pattern, mask and gradient ids must be unique per instance. In React use `useId()` and strip the colons.
- Exclude `<defs>` children and `.kk-ink` clones from the draw-in selector.
- React lint rules that forbid `setState` inside effects: toggle the draw state on the DOM node's `dataset` instead. With `noPropertyAccessFromIndexSignature`, write `dataset["draw"]`.
- `cloneNode` returns a `Node`; guard with `instanceof SVGGeometryElement` instead of a type assertion, and drop clones that fail it.
- Projects whose TS lib lacks `toSorted`, or whose lint forbids `Array.sort`, need an insertion pick for the accent strokes (see `pickHot`).
- Text inside a scaled SVG gets tiny on phones. It is decorative and `aria-hidden`, but keep labels short.
- Screenshots taken while a file is being edited show the draw-in restarting: Vite remounts the component. Shoot again without concurrent edits before calling it a bug.

## Verification

Run `scripts/freeze-shots.mjs` against the page (an `http://` or a `file://` URL). It scrolls the art into view, waits for the draw-in, then pauses every loop at the given times and screenshots, so you can check each beat of every story. Read the screenshots: look for strokes crossing the subject, labels detached from their lines, accent overload and elements outside the crop marks. Also shoot at 390 px wide.

```bash
node scripts/freeze-shots.mjs http://localhost:3000/ ".grid-selector" ./shots 0 1100 2300 3500
```

For a stage, freeze with the stage's `data-step` set to each step in turn, or screenshot on a schedule synced to the step length.

Run `scripts/hover-shots.mjs` to check the ink. It sweeps a mouse across the surface, screenshots on entry, mid-sweep, after settling and twice after leaving, and prints how many ink clones exist and how many are visible while hovered and after the recede.

```bash
node scripts/hover-shots.mjs http://localhost:3000/ ".card-selector" ./shots
```

Both need `playwright-core` (set `PLAYWRIGHT_CORE` to its path when it is not resolvable from the cwd) and Chrome (`CHROME`, default `/usr/bin/google-chrome-stable`). `freeze-shots` leaves the draw-in running and freezes everything else; it recognises the draw-in by animation names equal to or ending in `-draw` and `-fade`. Name your loops differently, or pass `SKIP=...` with your draw-in names. `WIDTHS` defaults to `1440,390`. `hover-shots` looks for `.kk-ink, .ink` clones; set `INK` for other names.

## Files

- `references/line-art.ts`: the shared runtime. `arm` measures and arms the draw-in, `float` drives parallax and tilt, `ink` is the hover, `hot` runs the hotspots, `follow` reports the pointer in user space. Copy it into the project.
- `references/kiekje-art.tsx`: `Art` (the svg with float, ink and hotspots attached to the nearest `.kk-surface`), `useDrawn` (arms a container and toggles live and draw on view), `useFollow`, `Hot`, `On`, `round` and `polar` for hydration-safe coordinates, and the drawing primitives.
- `references/kiekje-hero-art.tsx`: the exploded view (480 by 360), not on the live site but a complete pattern for a product overview.
- `references/kiekje-how-art.tsx` and `kiekje-how.tsx`: the four step cards (240 by 150 each) with their own loops and no hover motion.
- `references/kiekje-feature-art.tsx`: the capture, editor and gallery panels (240 by 160).
- `references/kiekje-keyboard-art.tsx` and `kiekje-keyboard.tsx`: the reactive overlay scene and the shortcut rows that drive it by `data-demo`.
- `references/kiekje-desktops-art.tsx`: the backend diagram (720 by 220).
- `references/kiekje-privacy-art.tsx`: the boundary scene with numbered callouts (720 by 260).
- `references/kiekje-art.css`: art tokens, draw-in rules, ink tones and every scene loop.
- `references/kiekje-page.css`: the section layouts around the art, including the step bars.
- `references/v1/`: the earlier four privacy cards (`kiekje-privacy-art.tsx`, `.css`, `kiekje-privacy.tsx`) and the how-it-works stage (`kiekje-step-art.tsx`, `kiekje-steps.tsx`, `kiekje-steps.css`) that the card and stage sections above describe.
- `assets/starter.html`: a framework-free page with the full system, the ink hover and one example scene; copy it and replace the scene.
- `scripts/freeze-shots.mjs`: timeline screenshots.
- `scripts/hover-shots.mjs`: ink hover screenshots and clone counts.
