+++
id = "01a268b2-98cb-7150-8e88-fe5b2caae6ed"
number = 339
title = "A task’s decision reaches its open code review, and doctor names reviews left open"
status = "approved"
tasks = ["ATM-967"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T05:21:04Z
updated = 2026-12-12T05:22:42Z
+++

Closes the state machine's hole 2 (docs/task-review-state-machine.md §6.3) and adds the §6.4 check for reviews already left open.

**The fix.** `atm task review approve|request-changes|reject` (and `atm task state` with those decisions) on a task that one code review waits on (waiting, live or sent back) now decides that review, under the review's rules:
- approving submits it with the note as its words;
- asking for changes submits it with the reason;
- rejecting closes it and rejects its tasks.

The review then moves every task it names, as a decision made in the dashboard does. It is `decide_task` in `atm-lib/src/changes/decide.rs`. It wraps `change_task_status` instead of living inside it, because the review's own submit calls `change_task_status`.

**Refused, with nothing written:**
- Its author decides it.
- An open comment blocks an approval.
- Several reviews wait on the task: the refusal names them, oldest first.
- `--status` is given with a decision that a review makes.

A task with no review waiting on it, or a draft review only, is decided on the task as before.

**Doctor.** It warns about each waiting or live review whose tasks have all left review since it opened, each one decided on the task. The warning gives the command that ends it: `atm review submit CR-N --approve` when every task was approved, otherwise `atm review close CR-N --reason …`. atm never decides a review itself (I23).

On this repository it names CR-267, CR-262, CR-241 and CR-159 (to close) and CR-205 (to approve).

**To check:**
- Is the approve/close split for the doctor's command right? A mix of approved and rejected tasks gets close.
- Is the CLI's line ("ATM-x: decided in CR-n, now approved") clear enough?
- `docs/agent/` changed (states, reviews): the agent sandbox runs before the release PR.
