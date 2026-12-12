+++
id = "01a2617b-bc39-751d-9b60-1b1802f1b09e"
number = 295
title = "A task of typed fields, read and written by serde only"
status = "approved"
tasks = ["ATM-932"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T19:43:48Z
updated = 2026-12-10T20:28:06Z
+++

A task is now a struct of typed fields, read and written by serde only. These are your CR-282 comments on `set_sprint`, the JSON processing, `check_note`, `answer_note` and `add_answers`. The handoff's ATM-932 section has the full account.

What to check:
- `crates/atm-common/src/task.rs` and `task/*`:
  - `Task` is built from ATM-935's record layout (`stored_record!`). Every time is an `Instant`. `sprint` is a `SprintId`, `release` a `ReleaseId`, `pr` a `PullRequestRef`.
  - Notes are `Note` records `{at, kind, text, by}`.
  - `HistoryEntry` is an owned record; it covers attempts, blocks, review rounds, sprint history and the last failure.
  - Review links are `CodeReviewLink` records.
- Checked texts: `NoteText`, `Question` and `Answer`, each at most `MAX_NOTE` (`TryFrom`). `check_note` is gone.
  - The check is on `NoteText` and not on `Note`, because a `Note` also carries its time, kind and author.
- The API works on these types:
  - `add_note(kind, &NoteText, …)` can't fail.
  - `add_answers(&[Question], &[Answer], …)`.
  - `set_sprint(Option<&SprintId>, …)`.
  - `set_release`, `unset_release` and `rename_release` take `ReleaseId`s.
  - `link_code_review(&CodeReviewLink, …)`.
  - Lists are `&[String]`.
  - `Task` has no `get`/`insert`/`Map` access any more.
- The record layout can now place the fields a change adds where atm always wrote them (`place`, `place_after`), so task files don't change.

Behavior: task files atm wrote, and the REST JSON, are unchanged. Changes:
- A field of the wrong type reads as absent and is written back as it was.
- A `pr` without an integer number is no pull request, and a `merged_at` that isn't a time is no merge.
- A list that isn't a list reads as empty.
- `atm task add` refuses a list entry that isn't text.
- A draft no longer writes `"id": null`.

`atm db doctor` still names wrongly typed task fields: it reads the raw JSON.

Left as text, for ATM-925:
- the task's `id` and `key`;
- the vocabulary IDs (status, type, priority, …);
- the list fields.

`phase` is a legacy number.

Note: the CR-294 round (`stored` renamed `json_record`, the `Value` pairs removed, `SprintEdit`) also reaches `Task`, so this code will change with it.

Checks:
- clippy clean
- 2247 tests pass
- repository checks 838
- CLI suite: 0 failures
