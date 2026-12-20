+++
id = "01a28e00-d78c-7465-8289-4691bfdbd607"
number = 473
title = "Live reviews: never approved, finish no task (first increment)"
status = "approved"
tasks = ["ATM-1123"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T11:12:29Z
updated = 2026-12-19T19:09:38Z
+++

First increment of ATM-1123 ([the live reviews design](docs/live-reviews-design.md) §4): **a live review is never approved, and never finishes a task.**

## What changed
- **The rules** (`atm-review/src/rules/table.rs`): Approve on a live review is refused ("CR-7 is live: it can't be approved (a live review is commented on and closed, never approved)"). Its decisions are Comment and Close; Request changes was already refused. The review page's `can.approve` now says no, with that reason, so the dashboard shows Approve disabled with the why (hiding it comes with the page work below).
- **`done`** (`atm-cli` `task state … done`): no longer looks for an approved live review. `live_approval_for` and `apply_live_approval` are gone. `approval_of` treats an approval whose last round is the working copy's (an old approved live review) as none, so it finishes no task.
- **Submit** no longer takes a checkpoint before approving a live review (there is no such approval now).
- `lifecycle::live_approval` / `check_live_approval` are renamed `standing_approval` / `check_standing_approval`, after what they do now: the two moves (into review, then approved) of an ATM-1112 approval that still counts.
- **Docs and skills**: `docs/agent/reviews.md` (the live-review paragraph and the status table) and the do-task and loop skills now say a live review is never approved and never finishes a task.

## Left for the next increments of ATM-1123
- The baseline commit (`live.baseline`, `--baseline`, the page's picker) replacing working rounds and checkpoints.
- Comments on ADR-018 anchors (blame origin, `Live`), which waits for ATM-1130.
- The page: the toast, no round picker, Approve hidden.

## Please check
- That refusing Approve outright, rather than hiding it on the page only, is what you want for live reviews already open.
- **The agent sandbox must run before the release PR merges**, since a skill and `docs/agent/` changed (AGENTS.md, Security).

## Verified
- nextest on atm-review, atm-lib, atm-cli, atm-api and the app: 2020 passed. Clippy is clean.
- The CLI suite passed, including the rewritten lifecycle test (refused approve, then comment and close, the task still in progress).
- The dashboard's repository checks passed (985).
