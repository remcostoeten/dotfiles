---
name: design-shootout
description: Build the same proof of concept design with several models at once (Claude Sonnet 5.5, Opus 5.5, Fable 5.2, Codex Sol, Codex Astra) and open one HTML file in Brave that holds every result for comparison. Use whenever the user asks for a proof of concept design, a POC, a redesign, a mockup or a quick HTML prototype of a component, a UI section or a whole page, and whenever they want to compare how different models design the same thing, even when they do not name this skill.
---

# Design shootout

One brief goes to every chosen model. Each model builds a self-contained HTML prototype on fast mode with high effort. A script collects the results into a single `compare.html` and opens it in Brave.

The prototypes are HTML only. Nothing in the repository is created, edited or deleted, by you or by the models.

Speed matters more than polish here. Keep recon short, write the brief, start the run. Do not test the prototypes, screenshot them or open them in Playwright or a preview browser before or after the run. The user judges them in Brave.

## 1. Ask which models

Ask before doing anything else, unless the user already named the models. Selecting several is the normal case.

| Key | Model |
| --- | --- |
| `sonnet` | Claude Sonnet 5.5 |
| `opus` | Claude Opus 5.5 |
| `fable` | Claude Fable 5.2 |
| `sol` | Codex Sol |
| `astra` | Codex Astra |

- In Claude Code, use `AskUserQuestion` with `multiSelect: true`. It takes four options per question at most, so ask two questions in one call: the three Claude models, then the two Codex models.
- Add a `None` option as the last choice of both questions, described as skipping that family. The user may want only Claude models or only Codex models. Treat `None`, or an empty answer, as zero models from that family. Only when both questions come back with no model, ask again.
- In Codex or any agent without a question tool, list the five in chat and wait for the answer.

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

Do not copy the design rules into the brief. The script appends `references/design-rules.md` to every prompt. Read that file once so the brief does not contradict it.

## 4. Run

```bash
~/.agents/skills/design-shootout/scripts/shootout \
  --brief /path/to/brief.md \
  --models opus,fable,sol \
  --repo "$PWD" \
  --title "Pricing card"
```

- `--models` takes the keys from the table, comma separated, or `all`.
- `--repo` is the directory the models may read. Leave it at the project root.
- A run takes several minutes. Start it as a background command and wait for it; do not rerun it while it is going.
- Results land in `~/.cache/design-shootout/<timestamp>-<title>/`: one folder per model with `index.html` and `log.txt`, plus `compare.html`.
- The script opens `compare.html` in Brave by itself. Do not open it a second time.
- `--rebuild <run dir>` rebuilds `compare.html` from an existing run without calling any model.

Sonnet 5.5 has no fast mode and runs at standard speed. The script reports the speed each model actually ran at.

## 5. Report

Tell the user the path of `compare.html`, which models finished and how long each took, and which failed, with the reason from that model's `log.txt`. Keys in the page: `1` to `9` pick a model, `0` shows all side by side, arrow keys step through, and the buttons on the right set the viewport width.

Do not rank the results or pick a winner unless asked. When the user picks one and wants it in the codebase, that is a new task: implement it following the project's conventions.

## When a model fails

Read its `log.txt`. A missing CLI or an expired login needs the user. For anything else, rerun only that model into the same run directory with `--models <key> --out <run dir>`. The script keeps the other results and rebuilds `compare.html` with all of them.
