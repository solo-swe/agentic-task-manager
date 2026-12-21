+++
id = "01a29548-f90d-744d-82b0-a48ce45f996d"
number = 518
title = "Design: the inbox as a collection of the task store"
status = "approved"
tasks = ["ATM-1167"]
author = "claude:04883633"
reviewers = []
baseline = "7e94017c0729b78638db70f0427f33ced2717350"
created = 2026-12-20T21:08:37Z
updated = 2026-12-21T00:28:54Z
+++

The design for ATM-1167: the inbox as a collection of the task store, in `docs/inbox-as-tasks-design.md`.

**The idea:** a project's task store holds collections, each with its own statuses, key prefix, numbers and a policy saying which task features apply. The tasks are `tasks`; the inbox is `inbox` (Created, Injected, Discarded; keys `ATM-IN-N`; no claims, loop, sprints or reviews; only people add and edit). An inbox item is a task record, so one model, one store implementation per backend, one merge driver, and one UI (the board already draws its columns from the vocabulary).

**What to look at:**
- §2.2, the policy table: whether it says everything the inbox's rules say today.
- §4, the inbox's own features made task features: the thread (comments with questions and answers) on every task, `became`, `from_project`.
- §5, the UI, and task editing designed once for both collections.
- §7, the migration, and the version bump that makes an older atm refuse the new inbox files.
- §10, the six build tasks; §11, seven questions with a proposal for each.
