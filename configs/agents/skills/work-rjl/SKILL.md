---
name: work-rjl
description: Rules for Remco's work repos for the car lease company, mainly the website-2022 monorepo (Symfony and Twig with Preact and TypeScript) and its tenants, plus the shared packages repo. Use when working under ~/dev/work, on Bitbucket pull requests, Jira tickets on the MAR board, the design system tokens, Figma comparisons or the test environments. Overrides the personal defaults where they differ. Project memories hold the details.
---

# Work: RJL

Work memories live in `~/.claude/projects/-home-remcostoeten-dev-work-website-2022/memory`. Read the ones that match the task before starting. This skill holds only what stays true across tickets.

## Different from the personal defaults

- **Lint and format with Prettier**, not Oxlint and oxfmt, in website-2022: `npm run lint` and `npm run lint-check`. Use 2 spaces, double quotes and semicolons there and match the existing files. Run the check on changed files only, `git diff --name-only <base>..HEAD | grep -E '\.(ts|tsx|js|jsx)$' | xargs npx prettier --check`, because the repo-wide run reports build artifacts. Prettier has no parser for `.twig` and `.php`, so filter those out.
- The shared packages repo uses the personal style: oxfmt, 4 spaces, no semicolons, no trailing commas, function declarations.
- New files are TypeScript. Existing JavaScript is not converted unless the page being built needs it.
- Never add PostHog or other analytics tooling to the work project.
- Do not put personal dev tooling files in the work repos.

## Commits, PRs and tickets

- Commit only when asked. "Fix this, don't push" leaves the change uncommitted.
- One short sentence per commit, one logical change each, squashed before master. No Claude trailer or link, ever.
- Never `git stash` here. Another session writes to the working tree. Verify by diffing.
- PR descriptions and Jira tickets are a few plain sentences in the board's own voice, in Dutch for the MAR board. No headed sections, tables or acceptance lists. Show the draft first and create it after approval.
- Look up reviewers in the project memory. Do not assign a reviewer who is not named for that stack.
- Reach Jira, Confluence and Bitbucket through the `twg` skill and CLI, not the Atlassian MCP connector. Triage a failing Bitbucket pipeline with `twg` or the `pipeline` script in `~/.config/dotfiles/bin`.
- A Bitbucket pipeline runs Prettier first, so a red build can be one unwrapped line. Check formatting before pushing.

## Design system work

- The Figma file is the spec. Build what it draws and nothing else, and take every icon from a Figma export. When Figma has no drawing for a state, leave it out and report it.
- Use `ds-` tokens, never hardcoded values. A missing value maps to the nearest token. A semantic token that re-aliases per store wins over a scale step, but never change the specced shape to reach one. Flag the missing token instead.
- Build shared UI in the base app (`templates/`, `assets/js/shared`, `sanity/`) so the other tenants inherit it. Apps differ only by their token CSS.
- Tailwind v4 utilities go inline in Twig and JSX. No `@apply`. Never write the legacy `--spacing-*`, `--gap-*` or `--block-spacer-*` utilities. Use the numeric Tailwind scale, and convert a legacy token on any line you edit, reading the real pixel value per breakpoint.
- UI icons go through the icon macro and the Icon primitive, not separate SVG templates. Separate files are only for logos and illustrations.
- After each finished UI part, build a hosted comparison page with Figma and web screenshots side by side and an overlay slider, so he can compare himself.
- For design system feedback rounds, the named design reviewer's word is final. Implement what they say and raise no side questions.

## Summaries and docs

- Focus on logic. Skip help text, usage and doc additions unless needed.
- Do not mention side effects on the other tenants unless something there changed or broke.
- Work READMEs are plain markdown, not the personal README house style. No em dashes, no tooling name-drops in docs.

## Where things are

- Worktrees: `~/dev/work/wt-*`. Test environments are per branch and come from a pipeline. Production deploys by tag through the ops repo and Flux, with one image per tenant.
- Verify locally against the docker Postgres. `apps/api/.env` can point at the cloud database.
- Run PHP checks through the docker recipe in the project memory. Two of its failures are environmental.
- Header Twig is wrapped in a `{% cache %}` block, so per-request state inside it leaks across pages.
- AVIF image sources were shipped and deliberately reverted. Do not reintroduce them.
