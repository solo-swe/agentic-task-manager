+++
id = "01a265b2-ad1c-76d5-b3a8-76cac78884d9"
number = 329
title = "Timeline specs name sprints by their ID, the model’s name"
status = "approved"
tasks = ["ATM-960"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:22:18Z
updated = 2026-12-12T05:28:23Z
+++

The task asked the timeline to show a sprint's `name`, else its ID, as before 9fc867bb. I fixed the specs instead, because **a sprint has no `name` in the model**:
- `meta.schema.json`'s `Sprint` has `id` described as "The sprint's name", and no `name` property.
- `Sprint::id()` is "Its name, which is also what tasks name it by", and `rename` changes the ID.
- Every real project names sprints that way (ours: "Simple Multi-user & UI Simplifications").

The old JSON code read a `name` field that only the e2e fixture still had (`id: 'S1', name: 'First'`), left from before sprints were named by their ID. `SprintSpan.name` being the ID is right, and `ReleaseMark` differs because a release does have a `name` in the schema.

**Changed**
- `timeline.spec.ts`: the fixture's sprints are `First`, `Second`, `Third` and Lifebook's `Pages`, with no `name` fields, and the specs follow. All 10 pass (5 failed before).
- `timeline/tests.rs`: the sprint test's active sprint carries a stored `name: "Third"` beside its ID. The timeline still shows its ID, the only name a sprint has.

**To decide:** if sprints should have a display name apart from their ID, that is a model change (schema, `Sprint`, the CLI's sprint commands, the dashboard), a task of its own.

ATM-962, which I filed for the same failures, is this task's duplicate.
