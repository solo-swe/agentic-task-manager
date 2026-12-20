+++
id = "01a2925b-090c-7073-b975-bb28ab2e8eb2"
number = 497
title = "A branch per task: the setting, refused where the store keeps the tasks with the work"
status = "approved"
tasks = ["ATM-1132"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T07:29:29Z
updated = 2026-12-20T07:30:59Z
+++

Narrowed on your word: no task branches with the JSON store, the rest later (ATM-1149, backlog, waiting on sidedb).

**What's in it**
- **The setting** (4d522d3): `meta.workflow.branches`, `shared` (the default) or `task`, set with `atm project workflow set --branches`.
- **The refusal** (b76799f): the task store says whether it can keep a branch per task (`Store::task_branches`). The JSON store answers "shared branch only" and says why. `--branches task` is then refused with that reason and nothing is written. No code outside the store names jsongit. The in-memory store says yes, unless a test asks it not to.
- **The rules with no I/O** (eb08fa0) and **the git operations** (da39646): kept for ATM-1149.
- **ADR-018 §5.1** records the limit.

**Cases tested:** the refusal with nothing written, and the shared setting still set (`settings::workflow::tests`); the JSON store saying shared only (`jsongit::tests`); the CLI scenario refusing `--branches task` on a real project.

The range holds other tasks' commits from the same stretch, because ATM-1132's commits don't apply without them. They are attributed to their own tasks.
