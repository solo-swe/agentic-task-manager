+++
id = "01a27dd2-fecf-755c-85ca-94b77be8d3a5"
number = 432
title = "The default review mode is async, not none"
status = "approved"
tasks = ["ATM-1097"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T07:48:29Z
updated = 2026-12-16T08:46:41Z
+++

With nothing set (task, its first component, the project's `meta.review`), atm now gives a task the `async` review
mode instead of `none`: an agent's done is refused until it opens a code review. A `none` at any level is kept.

## What to check
- **The fallback** (`crates/atm-common/src/vocabulary.rs`): one value, `ReviewMode::None` → `ReviewMode::Async`. A
  malformed `meta.review` reads as missing, so it gets `async` too. New unit test in `rules.rs`: nothing set gives
  `async`, a task's, a component's and the project's `none` are kept.
- **Tests that finish a task as an agent** now set `review: none` on that task (or the project), since they test
  finishing, not reviewing: atm-lib's `changes` tests, atm-cli's `task state` tests, the CLI suite's shared-branch test.
  The derived views say `async` (atm-lib's query test, the `list --derived` scenario).
- **Decision for you: the dashboard's review chip.** The detail panel showed `review: <mode>` for every mode but
  `none`, the old default. Left as it was, every task would carry `review: async`. It now leaves out the default,
  `async`, and shows `blocker`, `batch` and `none` (a task not reviewed says so). Without atm's values the dashboard
  takes `async` too. No screenshot baseline changes.
- **What agents read:** `atm docs states` names the order and the default; the skills `atm-do-task` (else `async`) and
  `atm-create-tasks`; the schema's description of `meta.review`. Since the skills and `docs/agent/` change, the agent
  sandbox runs before the release PR merges.
- **Not here:** the 0.51.0 changelog and What's new have no entry yet; the release task adds the line, with how to keep
  the old behavior (`meta.review: none`).

## Checks run
cargo nextest, the whole workspace: all pass. clippy (atm-common, atm-lib, atm-cli) and fmt clean. The CLI suite: all
pass but its known TODOs. Dashboard: check clean (955), unit tests 2108 with coverage, floor held, the review and
detail panel tests. Functional e2e: 758 passed, the 67 screenshot tests failing locally outside Docker as always.

Test report: `docs/test-reports/ATM-1097/report.md` (the chip for `none`, none for `async`, Chromium and WebKit, dark
and light).
