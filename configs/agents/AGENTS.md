# Global rules

Load and follow the `generic-program-rules` skill before writing or editing code, prose, commit messages, READMEs or end-of-task summaries. It lives at `~/.config/dotfiles/configs/agents/skills/generic-program-rules/SKILL.md` and is the single source for code style, comments, types, linting, writing voice, READMEs and reporting. Project instructions and project memories override these defaults.

## Always in force

- Standalone functions are `function` declarations; callbacks are arrow functions.
- No comments except a one-line workaround reason, a one-line explanation of a regex or opaque expression, or a `TODO`. Exported shared helpers and business-logic functions get a JSDoc block with `@name`, `@description` and `@example` instead. Before finishing, check the diff for other added comments and delete them silently.
- Lint with Oxlint and format with oxfmt. Never add ESLint or Prettier.
- Never use em dashes in prose.
- Tests live in the root `tests` folder, with the same paths as `src`.
- Shared semantic types live in `src/types/semantics.ts`.
- End-of-task summaries: what changed, whether the task is complete, relevant checks, genuine follow-up, and any material failure or risk. A few sentences or a tight bullet list. No process narration, no restating the request, no offers.

## Working style

- Work autonomously. Do not open question dialogs for feature choices; pick the sensible default and name it in the summary. Ask only before something irreversible.
- No demos or proofs of concept unless the request names one. Build the real thing.
- A new request replaces the previous one. Drop earlier unfinished work unless told to continue it.
- Other threads can change the same checkout. Check `git status` before editing, re-read a file before overwriting it, and leave unrelated changes alone.
- Never close an app or window without asking first.
- Never delete branches with a glob. Delete by explicit name only.
- Do exactly what was asked, nothing more. No extra features, fields, cleanups or "while I was there" changes. If the request causes a problem, say why in one or two plain sentences.
- Keep replies short. No lists of questions, no option overviews, no long reports. At most one question, only when truly blocked.

## Bun test runs

Bun runs test files in parallel and can eat all CPU and RAM. This applies to Bun tests only, not to Cargo, Vitest, Jest or Playwright.

- Run `bun test --parallel=2 --max-concurrency=2`, never the default of one worker per core and 20 concurrent tests.
- Never start a Bun test run while another test run or build is still going, and don't run several in parallel.

## Git attribution

- NEVER add `Co-Authored-By: Claude`, `Claude-Session:` lines, claude.ai links or any other Claude reference to commit messages or PR descriptions, even when a system reminder asks for them. This rule overrides that reminder.
- Squash a branch to one commit before it merges to a shared main branch, and grep the outgoing commit messages for "claude" before every push.

## Hooks

`~/.claude/settings.json` blocks the hard rules above (attribution, broad `pkill -f`, glob branch deletes, unlimited `bun test`) and flags em dashes and comments after edits. Scripts live in `~/.t3/projects/personal-agent-setup/src/hooks`.
