# Fast Link: start navigation on press

[Fast Link](https://github.com/vercel-labs/fast-link) starts the work for a link when the mouse button goes down instead of when it comes up. The time saved is roughly how long the button is held. It does not fix a slow page, so fix the route first (tracks A, B and G) and add this last.

It only covers plain left mouse clicks on links within the app. Touch, keyboard and modified clicks keep their normal behavior, so phones gain nothing.

## Requirements

Checked on 2026-12-12 with `@fast-link/next` 0.1.1. The package is new, so read its README and changelog again before adopting it.

- App Router, Next.js 16, React 19, Node.js 22 or later.
- Release mode also needs Next.js 16.5.0 or later with `experimental: { prepareNavigation: true }`. Without both it is no faster than `next/link`.

## Choose a mode per link

| Mode | What happens | Use it for |
| --- | --- | --- |
| `immediate` (default) | Navigates on press. Moving away does not cancel it | Plain navigation: menus, docs sidebars, pagination |
| `release` | Prepares on press, navigates on release. Moving away cancels it | Links that must stay cancellable, or that have an `onClick` guard |
| `native` | Normal link behavior | Everything below |

- On a route that is already prefetched, only `immediate` is faster. On a route that still needs a request, both save about the same.
- `immediate` fails WCAG 2.5.2 Pointer Cancellation (level A). Always say so when recommending it. Use `release` or `native` on sites that must meet WCAG, such as client and work sites.
- Keep links native when they submit, buy, delete, sign out, download, open a modal or menu, or lead to another app. Use `mode="native"` or `data-no-fast-link`.

## Add it

1. Measure normal `next/link` navigation on a production build first.
2. `bun add @fast-link/next`, then read the skill that comes with the package: `node_modules/@fast-link/next/skills/fast-link/SKILL.md`. It matches the installed version and wins over this file.
3. Use `FastLink` for a single link and `FastLinkRegion` around a group that shares one mode. A region renders a `div`, so do not put it directly inside `ul`, `ol`, `table` or `p`.
4. Change the Next.js version or the experimental flag only when the user agrees.

## Verify

- Immediate: navigation starts before release, and runs once.
- Release: holding does not navigate, releasing does, and moving away cancels.
- Keyboard, touch and modified clicks work as before. Guards still block.
- Measure again on a production build, and report only the gain you measured.

## Side effects

- `useLinkStatus().pending` does not update for these navigations.
- Chrome does not report immediate navigations as soft navigations, so monitoring can count later CLS and INP on the previous page.
