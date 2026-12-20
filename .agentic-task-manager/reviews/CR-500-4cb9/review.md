+++
id = "01a29280-d8f9-7777-bdf8-050921ab4cb9"
number = 500
title = "atm status: where the project stands, at a glance"
status = "approved"
tasks = ["ATM-1145"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:10:47Z
updated = 2026-12-20T08:26:07Z
+++

A top-level `atm status`: the short view, read first. `atm project status` stays the long report; both are built on `status_report`.

**What it shows, in order**
- The active sprint: its name, due date, `x of y done` (skipped counted apart), its goal, and how many tasks are to do, in progress, in review and blocked. With no active sprint: `Sprint: none active`.
- The project's progress: every task, the archive included, done out of not skipped.
- In progress (who has each task), in review (its CR and whom it waits on: the named reviewers, else "anyone but <author>") and blocked (on whom, and its first question). An empty list says `none`.
- `--json` gives the same `Glance`.

**Where to look**
- `atm-lib/src/status/glance.rs`: `glance(project)` and its view types. It reads review headers only when a task in review links a review. `TaskInReview` gained `review` (the task's last CR) for this.
- `atm-cli/src/commands/project/glance.rs`: the text.
- `docs/agent/commands.md`: when to use which.

**Tests:** atm-lib unit tests (no sprint, an empty sprint, each count, the lists with a review, reviewers or none, and a review that names no one), CLI unit tests (text and JSON), and a scenario (`glance.json`). `cli.test.mjs` lists the new command.
