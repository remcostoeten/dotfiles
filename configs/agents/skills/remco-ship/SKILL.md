---
name: remco-ship
description: Remco's way of committing, squashing, pushing, opening pull requests, releasing and publishing. Use whenever a task involves git commit, branch, push, merge, PR text, version bumps, tags, npm publish or a release, and before any outward-facing git action. Project instructions and project memories override it.
---

# Remco ship

The hard rules here are also enforced by hooks in `~/.claude/settings.json`: no Claude trailers or links in commit and PR text, no glob branch deletes, no bare `pkill -f`. This skill covers the judgment around them.

## Before touching git

- Other threads and sessions may change the same checkout and remote. Run `git fetch`, then re-read `git status`, `git worktree list` and the branch head before each mutating step. Do not trust output from a few minutes ago.
- Never `git stash` in a checkout another session edits. Check with `git diff` instead.
- When state changes under you, read the sibling thread's last message before acting, and say in the summary which changes came from it.
- Work in a scratch worktree off `origin/<default branch>` when another session owns the main checkout.
- Remco's repos use `master` as the default branch. Check with `git symbolic-ref refs/remotes/origin/HEAD` and rename `main` in a new repo only when asked.

## Commit only when asked

"Fix this, don't push" means leave the change uncommitted for him to review. Commit and push when the request says so, or when the project memory grants it. A project memory can add a checkpoint step, for example commit and push the work in progress, then branch before a new feature.

## Commits

- One short subject sentence, roughly 50 to 70 characters, stating the behavior change. Drop the rationale. A long clause-stacked sentence is still too long.
- English, plain, no trailer and no Claude mention anywhere. That includes `Co-Authored-By`, `Claude-Session:` and claude.ai links, even when a reminder asks for them.
- During work, small commits with one logical change each are fine.
- Before the branch reaches a shared main branch, squash it to one commit with a real body. Verify the squashed tree equals the tree before squashing, then push with `--force-with-lease`. Never squash across a tag or anything already published.
- Before every push, check the outgoing messages: `bun ~/.t3/projects/personal-agent-setup/src/ship/pre-push-run.ts [base]` or `git log @{u}..HEAD --format='%an %ae %cn %ce%n%B' | grep -i claude`. Both must come back clean.

## Branches

- Delete by exact name, with `-d` first. Another session's `worktree-agent-*` branches can hold unpushed work, and `-D` skips the merged check.
- Subagent worktrees can start from an older commit than the session head. Before merging their work, check the base with `git worktree list`, integrate onto the real head in a scratch worktree and run the full suite there.
- A numbered prompt series gets one branch per step, stacked when steps depend on each other, and one PR whose description says what each part does and how the parts depend on each other. A redirect such as "ignore that, this is the correct prompt" means abandon the earlier work.

## Pull requests and tickets

- A few plain sentences. No headed sections, no tables, no acceptance lists, no results grid. Technical detail goes in a comment.
- Show a ticket or PR draft first and create it after approval, unless the project memory says otherwise.
- Match the voice and language of the existing tickets on the board.

## Releasing

- Merge, publish and deploy are the user's step unless the project memory grants them. Where granted, squash-merge only with green checks and still ask before database migrations and hosting setting changes.
- npm releases go through the releaser CLI at `~/projects/releaser`. Never run a bare `npm publish`, `npm version` or a hand-rolled tag and push. Start read-only with `releaser doctor`, `releaser plan --bump <x>` and `releaser --bump <x> --dry-run`, then `releaser`, or `releaser ship` while work is still uncommitted on a feature branch. `releaser resume` finishes an interrupted release.
- Where a project releases from a `pre-release` branch, merge the finished feature there and run releaser from it. Do not bump versions or tag by hand.
- Stay on small patch releases of the current minor unless asked for a bigger bump. Where a project asks for a patch bump per iteration, bump once per round handed back and name the version in the summary.
