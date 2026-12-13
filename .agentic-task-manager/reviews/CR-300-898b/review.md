+++
id = "01a26223-0fbe-773e-9340-77404c03898b"
number = 300
title = "minimatch 11.0.12, past GHSA-3924-r96c-gp9w"
status = "approved"
tasks = ["ATM-937"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T22:46:34Z
updated = 2026-12-11T00:23:10Z
+++

Dependabot alert GHSA-3924-r96c-gp9w (low) on minimatch: 11.0.6 to 11.0.9 are affected, and 11.0.10 fixes it.

**The change:** minimatch was already a pnpm override at 11.0.8 (ATM-837), because ESLint and typescript-eslint still ask for 10.x. The override is now 11.0.12, the newest release, and its comment names the advisory.

**Exposure:** a development dependency only (ESLint). Nothing in the built dashboard or in atm uses it.

**Checks:**
- `pnpm why minimatch` shows only 11.0.12.
- `pnpm install --frozen-lockfile` passes.
- `pnpm run check` (svelte-check, ESLint, Prettier, the repository checks) passes.
- The unit tests pass (1475).

The CHANGELOG entry is left to the release task, in a note on the task, as the rest of the sprint's entries are.
