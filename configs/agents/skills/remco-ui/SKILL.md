---
name: remco-ui
description: "Remco's standing UI decisions: Tailwind-only styling, a cnfast `cn` for class names (asks to migrate from tailwind-merge, clsx or classnames), recolouring instead of rings and outlines for states, motion rules, animated icons that move on hover without flashing, inline interactions instead of dialogs, keyboard reachability, instant feedback, copy that does not read as AI, and plain showcases. Use when building or reviewing UI, components, styling, animations, icons, copy or demo pages in any of his projects, and whenever icon animations flash, blink or redraw on hover. Works next to impeccable, frontend-design and animate. Project instructions and project memories override it."
---

# Remco UI

These are decisions he has repeated across projects. Where a project memory says otherwise, the project wins.

## Styling

- Style with Tailwind v4 utilities inline in the markup or JSX. No component stylesheets and no `@apply`.
- CSS files hold only what utilities cannot express: pseudo-elements, `@keyframes`, scoped custom properties, selectors that reach descendants or states, long gradients. A class that restates utilities is "useless css".
- Reuse the project's design tokens first. When a value has no token, take the nearest token or the 4px Tailwind step. Never hardcode.
- When the theme defines no text sizes, Tailwind's own scale (`text-xs`, `text-sm` and up) is the named scale. Do not add sizes to the theme unless he asks. `text-xs` to `text-9xl` also set a line height, so check elements without a `leading-*` class. In the summary, give the mapping, name the sizes that collapsed into one step, and list any box that had to grow.
- Component files are kebab-case. A component's main props type is `Props`.

### Class names

- Compose class names with one `cn` built on cnfast, exported from a single `cn.ts` where the project keeps shared helpers.
- When the project composes classes with `tailwind-merge`, `clsx` or `classnames`, ask once whether to migrate to cnfast. Explain why: cnfast has the same API and gives byte-identical output to `clsx` + `tailwind-merge`, it runs faster, and `createCn` keeps the merge config in one file. On a yes, run `npx cnfast migrate`, create `cn.ts` with `createCn`, and point every import at it. On a no, keep the existing helper.
  - The question is due in any task that edits class names there, even when the helper itself stays untouched. Look at what `cn` imports before the first edit.
  - Do not hold up the task for the answer. Finish it with the existing helper and end the summary with the question. Ask first only when the task changes the helper or its merge config.
  - Never migrate without a yes, and keep the migration out of the diff of the original task.
  - Save the answer in the project memory and do not ask again in that project.
- When `cn` merges Tailwind classes (cnfast or `tailwind-merge`) and the theme adds a name behind a prefix Tailwind already uses (`text-*` sizes, `rounded-*`, `grid-cols-*`, `shadow-*`), register it in the merge config: `extend.theme` for sizes and radii, `extend.classGroups` for named templates. Use `createCn` with cnfast and `extendTailwindMerge` with tailwind-merge. Without that, the merger reads `text-body` as a colour and drops it next to `text-muted`. Add the name to `cn` in the same change that adds it to the theme.

## States

- Never use a ring, outline, box-shadow halo or border-left highlight for hover, focus, active or selected states. Recolour instead:
  - no background: text and SVG colour only, brighter on hover, the accent on focus and active
  - has a background: change the background
  - has a border: change that border's colour, never add one
- `outline: none` on `:focus-visible` is deliberate where he set it. When focus is hard to see, strengthen the colour change.
- Focus must also never change a border, outline, ring or shadow when a dialog focuses its first field.

## Motion

- He has decided against `prefers-reduced-motion` handling in several projects and said so twice. Do not add media queries, `motion-reduce:` variants, reduced fallbacks or a setting unless the project asks for it.
- Icon animations never start from nothing. No draw-in from zero, no `scale(0)`, no whole-glyph opacity 0. Part of the shape stays visible on the first frame, draws start around 60% visible and scale-ins at 0.45 or more. Shapes that become unrecognisable when partly drawn get a transform animation.
- Icon hover animations must not feel rushed. Use a softer curve such as `cubic-bezier(0.45, 0, 0.15, 1)` and roughly 600 to 1100 ms.
- Build a showcase or demo plain: one view he can drag, still images with one sentence each, and the facts. No scroll-driven or cinematic camera work, no Next and Back steppers, no autoplay, unless he asks for it.
- For icons that move on hover, read `references/animated-icons.md` first. It has the contract, recipes, templates and checks.

## Interaction

- No `alert`, `prompt`, `confirm` or modals for in-app flows. Use inline affordances in place: an input row inside a list, a two-step inline confirm for destructive actions, an anchored popover menu.
- Toasts use `@remcostoeten/notifier`, never sonner. Mount one `<Notifier />` at the root and always catch rejections from `notify.promise`.
- Feedback is instant. Update the in-memory store synchronously, close the UI in the same frame, persist in the background and roll back with a toast on failure. Never await a write or a network call before visible feedback. Escape cancels immediately and does not depend on where focus is.

## Keyboard

- Every action has a keyboard route that works on a 60% keyboard with no function keys. Never make F keys, Home, End, PageUp, PageDown or the Menu key the only route. Add a letter or `Mod+` binding and a `Shift+arrow` alias. Context menus can use `Mod+.`.
- Icon-only unlabelled toolbar buttons are reachable with plain Tab, not only with arrows.

## Design source

- When a Figma file or a reference exists, build only what it draws. No invented states, looks or icons. Take icon path data from the export. When the design has no drawing, leave it out and report it.
- Do not extend a fix past the element he named, even when the neighbouring layout shows the same symptom.

## Copy

- Load `agent-writing` and `design:ux-copy` before writing any visible copy, and put that instruction in every brief handed to a subagent.
- No em dashes. No USP lines, filler or marketing talk. When he flags one instance, remove the same pattern everywhere on the site, and keep functional content such as demos, code and real docs.
