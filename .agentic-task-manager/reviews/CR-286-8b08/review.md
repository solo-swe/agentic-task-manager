+++
id = "01a2607f-e9c4-71af-ae38-6b2db5f68b08"
number = 286
title = "A task's edits as methods"
status = "approved"
tasks = ["ATM-923"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T15:08:45Z
updated = 2026-12-10T17:33:21Z
+++

A task's edits as methods (ATM-923).

What to check:
- `atm_common::edits` is gone; each function is a method of what it changes:
  - `task/notes.rs` (new): `NoteKind` (the seven kinds the schema lists), `MAX_NOTE`, `check_note`; `Task::add_note` (always checked) and `Task::add_answers` (a block's answers in one note, never checked, as their parts were). The `checked: bool` argument is gone.
  - `task/writing.rs`: `touch`, `back_to_todo`, `end_attempt`, and `add_interval`, now private.
  - `task/editing.rs`: `set_sprint`.
  - `Vocabulary`: `statuses_of`, `status_for`.
- Typed: a note's kind is `NoteKind`; who changes a task is an `Actor` in the methods and the state machine's `change_status` (callers pass `project.actor()`; the worktree resolution parses its stored name). Left for ATM-925, with a note on it: time stamps, sprint and status IDs, `start`/`complete`'s `by`, which run through all of Task's writing API.
- The state machine: the unblock's answers come from `asked` and the options in `apply` (`add_answers`), not a string built before the guards.
- Tests moved with the code, every case kept, more added (touch, the attempt's end by status, a project's own to-do status, `end_attempt`'s once-only and clock-behind cases, `set_sprint`, which had none).
- One edge: a lapse's failure note naming an agent past 500 characters is left out (it was written unchecked).

Checks: clippy clean, 1907 unit tests, 199 integration tests, the CLI suite (exit 0), repository checks 838.
