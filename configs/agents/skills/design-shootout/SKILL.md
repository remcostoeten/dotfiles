---
name: design-shootout
description: Build the same proof of concept design with several models at once (Claude Sonnet 5.5, Opus 5.5, Fable 5.2, Codex Sol, Codex Luna, Gemini 4 Neon, Carbon and Hydrogen, Gemini Orchestrator Argon) and open one live HTML page in Brave that holds every result for comparison, with ratings, notes and follow-up rounds. Use whenever the user asks for a proof of concept design, a POC, a redesign, a mockup or a quick HTML prototype of a component, a UI section or a whole page, and whenever they want to compare how different models design the same thing, even when they do not name this skill.
---

# Design shootout

One brief goes to every chosen model. Each model builds a self-contained HTML prototype on fast mode with high effort, except Luna, which runs on xhigh, and the Gemini 4 models, which run on medium by default. A script opens `compare.html` in Brave right away and fills in each design the moment its model finishes. The user rates the designs in that page and copies the feedback, which starts the next round.

The prototypes are HTML only. Nothing in the repository is created, edited or deleted, by you or by the models.

Speed matters more than polish here. Keep recon short, write the brief, start the run. Do not test the prototypes, screenshot them or open them in Playwright or a preview browser before or after the run. The user judges them in Brave.

## 1. Ask which models

Ask before doing anything else, unless the user already named the models. Selecting several is the normal case.

First run `~/.agents/skills/design-shootout/scripts/shootout --check`. It takes a few seconds and prints which models the user's accounts offer. Leave the unavailable ones out of the question. The run skips them too, so they never cost a wait.

| Key | Model |
| --- | --- |
| `sonnet` | Claude Sonnet 5.5 |
| `opus` | Claude Opus 5.5 |
| `fable` | Claude Fable 5.2 |
| `sol` | Codex Sol |
| `luna` | Codex Luna, xhigh effort |
| `neon` | Gemini 4 Neon, medium effort |
| `carbon` | Gemini 4 Carbon, medium effort |
| `hydrogen` | Gemini 4 Hydrogen, medium effort |
| `argon` | Gemini Orchestrator Argon, no effort setting |

The Gemini 4 models also run on other efforts with a suffix: `neon-low`, `neon-high`, `neon-xhigh`, `carbon-low`, `carbon-high`, `hydrogen-low`, `hydrogen-high`, `hydrogen-xhigh`. Use these only when the user names an effort. `all` leaves them out.

A key can carry a design direction after `@`, such as `opus@calm and minimal` or `neon@bold`. The model then commits to that direction, so the designs differ more. The same model can appear several times with different directions: `opus@calm,opus@bold,opus@dense`. Add directions only when the user asks for them or for more variety.

- In Claude Code, use `AskUserQuestion` with `multiSelect: true`, in two calls. First ask which families to use: Claude, Codex, Gemini. Then ask one question per chosen family, all in one call, listing only that family's models.
- Never ask about a family the user did not choose, and never add a `Skip` or `None` option. The question dialog in T3 Code keeps its next button disabled until something is selected, so an unwanted family must not become a question.
- In Codex or any agent without a question tool, list the models from the table in chat and wait for the answer.

## 2. Get the instructions

If the user has not said what to design, ask for it in the same turn as the model question. Take whatever they give: a description, guidelines, a screenshot path, a file to redesign. Ask whether they want interactivity or animation only when the instructions leave it open and it matters for the piece.

## 3. Write the brief

The models start with no context, so the brief carries everything. Write it to a temporary file, never into the repository. Gather the facts by reading the repo, not by guessing.

Include, in this order:

1. **Instructions.** The user's words, verbatim, then one sentence restating what the piece is and where it lives.
2. **Scope.** Component, UI section or entire page, and the surrounding context it should be shown in.
3. **Palette.** The source, in this priority: guidelines the user gave, then the project's stylesheet or tokens (CSS variables, Tailwind theme, design tokens file), then the styling found in the repo's components. Paste the actual values, name and hex or oklch, not a pointer to a file. Say so plainly when no palette exists.
4. **Type and shape.** Font stacks, type scale, radii, spacing scale, as found.
5. **Existing source.** Absolute paths of the files to redesign or to match, and the markup or content they hold when it is short.
6. **Interactivity and animation.** Either "none" or exactly what should move and respond.

For a redesign, also find the current design for `--original`: the URL of a running dev server page, an HTML file, or a screenshot the user gave. It shows as the first tab. Skip it when none of those exists; do not start a server for it.

Do not copy the design rules into the brief. The script appends `references/design-rules.md` to every prompt. Read that file once so the brief does not contradict it.

## 4. Run

```bash
~/.agents/skills/design-shootout/scripts/shootout \
  --brief /path/to/brief.md \
  --models opus,fable,luna \
  --repo "$PWD" \
  --title "Pricing card" \
  --original http://localhost:3000/pricing
```

- `--models` takes the keys from the table and the effort variants below it, each optionally with `@direction`, comma separated, or `all`.
- `--repo` is the directory the models may read. Leave it at the project root.
- A run takes several minutes. Start it as a background command and wait for it; do not rerun it while it is going.
- Results land in `~/.cache/design-shootout/<timestamp>-<title>/`: `r1/<model>/` per model with `index.html` and `log.txt`, then `r2/` and so on for later rounds, plus `compare.html`, `state.js` and `meta.json`.
- The script opens `compare.html` in Brave at the start, before any model finishes. Do not open it again. The open page reads `state.js` every few seconds, so new designs and new rounds appear in it by themselves.
- `--rebuild <run dir>` rewrites `compare.html` and its data for an existing run, also for runs made before rounds existed.

Sonnet 5.5, Luna and the Gemini models have no fast mode and run at standard speed. The Gemini models run through the Antigravity CLI, `agy`. The script reports the speed each model actually ran at.

## 5. Report

Tell the user the path of `compare.html`, which models finished and how long each took, and which failed, with the reason from that model's `log.txt`.

Keys in the page: `1` to `9` pick a tab, `0` shows all side by side, arrow keys step through, `[` and `]` switch rounds, `f` opens the feedback panel, `e` selects an element in a design, `b` toggles blind mode. The buttons on the right set the viewport width. In the feedback panel the user gives stars, marks winners, writes notes and notes on selected elements. Blind mode hides model names, timings and the usual order until a winner is marked.

Do not rank the results or pick a winner unless asked.

## 6. Next round

The page's Copy feedback button puts text on the clipboard that starts with `design-shootout feedback`. When the user pastes it:

1. Save it to a temporary file, never into the repository.
2. Run the next round in the background, with the winners from the text in `--from`:

```bash
~/.agents/skills/design-shootout/scripts/shootout --next <run dir> --feedback /tmp/feedback.md --from opus,neon
```

- Without `--models`, the round uses the models that succeeded in the previous round, without their directions. Pass `--models` when the user names others.
- Without `--from`, the models start fresh from the brief and the feedback.
- The open page shows the new round by itself. Do not open it again.
- `--from` records the winners. When the user picks a final design without another round, record it with `--pick <run dir> --from <ids>`.
- `shootout --stats` shows how often each model was picked against how often it was shown.

When the user wants a picked design in the codebase, that is a new task: implement it following the project's conventions.

## When a model fails

Read its `log.txt`. A missing CLI, an expired login or a model the account does not offer needs the user. For anything else, rerun only that model into the last round of the same run with `--models <key> --out <run dir>`. The script keeps the other results and the open page picks up the new one.
