+++
id = "01a2641f-d5b6-7217-ac8e-030aa8e92778"
number = 319
title = "Another project's dependency checked from a project in memory, no hang"
status = "approved"
tasks = ["ATM-957"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T08:02:17Z
updated = 2026-12-12T08:31:24Z
+++

ATM-957: another project's dependency, checked from a project in memory.

**Finding:** it does not hang at HEAD. A decision on a task sent back from review, waiting on another project's task, is checked in milliseconds:
- the other project not listed: refused, as waiting on it (missing);
- listed and done there: passes.

The new test is `a_decision_reads_another_projects_dependency` in `crates/atm-lib/src/reviews/commands/tests.rs`. It runs the foreign closure in `check_decision`.

**Why neither kind of project can wait on itself here:**
- the decision is checked while nothing is being written;
- reopening a memory project only copies its data under a brief lock;
- a folder project's open reads its files without the task file's lock.

**Most likely cause of the hang ATM-948 saw:** the registry before ATM-949 and ATM-950, which still read the state folder on disk. This is not reproduced, so not confirmed.

The handoff has a section on it. The foreign labels left waiting on this task go to the close (ATM-956).
