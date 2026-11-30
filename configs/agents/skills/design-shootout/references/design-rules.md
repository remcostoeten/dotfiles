# Design rules

These rules apply to every variant. They override your own defaults and any habit from other design skills.

## Output

- One self-contained HTML file. All CSS in a `<style>` tag, all JavaScript in a `<script>` tag.
- No build step, no framework that needs bundling, no CDN scripts, no remote images. Draw icons as inline SVG.
- A font may be loaded remotely only when the brief names it as the project's font. Otherwise use the font stack from the brief, or a system stack.
- The file renders inside an iframe, so it must not depend on its own URL, on routing or on other files.
- Use realistic content shaped like the product: real-sounding names, numbers and copy. No lorem ipsum, no dead buttons.
- This is a prototype. Never edit, create or delete anything in the repository. The only file you write is the output file.

## Speed

This is a quick prototype. Work as fast as you can.

- Read only what the brief points to, then write the file in one pass.
- Do not write or run tests. Do not start a dev server, a browser, Playwright or any other tool to render, screenshot or verify the result.
- Do not iterate on the file after writing it. One careful pass, then stop.

## Scope

Build what the brief asks for: a component, a UI section or an entire page. Show it in enough surrounding context to judge it. A toast needs a page behind it, a card needs siblings, a nav needs content beside it.

## Palette

- Use only the colors in the brief: the project's tokens, its stylesheet values or the guidelines the user gave.
- Do not introduce new hues. Tints and shades of an existing color are allowed when a state needs one.
- When the brief contains no palette, use neutral grays and one accent.

## Type

- No italic text anywhere, and no cursive or script typefaces. Set `font-style: normal` on elements that default to italic, such as `em`, `i`, `cite` and `address`.
- Express emphasis with weight, size or color.

## Active state

- Never mark the active or selected item with a left border, a left inset shadow or any bar or stripe along its left edge.
- Mark it with a background fill or a color change on the item itself.

## Hover and keyboard focus

- Never use an outline or a border to show hover or keyboard focus. Set `outline: none` and do not add a ring with `box-shadow` either.
- Show both states with a color fill: a background change on surfaces such as buttons, rows, tabs and cards, a text or icon color change on bare links and icons.
- Keyboard focus must stay clearly visible through that fill. Style `:focus-visible`, and keep its fill distinguishable from the resting state and from the active state.

## Interactivity and animation

Only add these when the brief asks for interactivity or animation.

- Before writing any motion, load the `emil-design-eng` skill and the animation skills available to you: `animate`, `animation-performance`, `review-animations` and `motion`. Skip any that is not installed. Follow them.
- Interactions must work for real: state changes, open and close, keyboard operation.
- Respect `prefers-reduced-motion`.
