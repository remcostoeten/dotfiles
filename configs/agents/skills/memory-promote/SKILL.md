---
name: memory-promote
description: Reviews Remco's Claude memories and proposes which recurring feedback should become a global rule in AGENTS.md. Reports conflicts between memories and the global rules, and notes that point at files or tools that no longer exist. Report only, never edits memories or AGENTS.md. Use when asked to promote memories, clean up memories, check whether memories contradict AGENTS.md, or decide what belongs in the global rules.
---

# Memory promote

Reads every memory under `~/.claude/projects/*/memory` and reports. It never writes to a memory, to `AGENTS.md` or to a skill.

## Run

```bash
bun ~/.t3/projects/personal-agent-setup/src/memory-promote/scan.ts
```

Flags: `--min-projects 3` (default), `--root <dir>` for another memory root, `--agents <file>` for another rules file.

## What the report holds

- **Promotion candidates:** feedback topics that recur in at least three projects. A line marked "Possibly already in AGENTS.md" is probably covered.
- **Staying local:** the count of topics in fewer than three projects. These are deliberate project choices and stay where they are.
- **Conflicts with AGENTS.md:** feedback that affirms something a global rule forbids, such as Prettier, colocated tests or `__tests__` folders. A conflict is not an error. A project memory overrides the global default, so the usual outcome is to keep both.
- **Stale or obsolete notes:** memories that name absolute paths that no longer exist, or whose description says abandoned, deprecated or superseded. Cache, worktree and glob paths are ignored.

## What to do with it

1. Open the files behind each candidate before judging it. The grouping compares names and descriptions only, so a group can mix topics.
2. Propose a rule only when the memories agree and nothing in them is tied to one project, one date or one person. Write the rule as one imperative line in the style of `AGENTS.md`.
3. Show the proposal as a diff of `~/.config/dotfiles/configs/agents/AGENTS.md` and wait. `AGENTS.md` stays short, so a proposal that does not fit in one line belongs in a skill instead.
4. List every conflict with both sides quoted, and say which side wins for which project.
5. List stale notes by file. Marking them for removal is the furthest this skill goes. Deleting memories is the user's call.

## Known standing conflict

`AGENTS.md` says tests live in the root `tests` folder. Several projects chose `__tests__` or `__test__`. The global rule is a default for new code and the project memories keep their own folder name.
