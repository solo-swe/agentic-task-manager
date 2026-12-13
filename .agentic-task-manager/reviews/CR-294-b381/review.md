+++
id = "01a26160-f165-7415-b5c7-2a2b1667b381"
number = 294
title = "The stored records of typed fields, read and written by serde"
status = "approved"
tasks = ["ATM-935"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T19:14:32Z
updated = 2026-12-10T20:44:15Z
+++

The stored records are now structs of typed fields, as CR-291 c7–c9 asked. The handoff's ATM-935 section has the full account.

What to check:
- `crates/atm-common/src/stored.rs` (new) is the shared way a record is read and written:
  - The lenient readers: a field of the wrong type reads as absent, never as a refusal of the whole record.
  - `StoredLayout`: the fields a record doesn't read as stored (unknown, or of the wrong type) are written back as they were, in the file's order, until the record changes them.
  - `stored_record!` gives a `#[serde(remote = "Self")]` record its traits.
  - So a file atm wrote reads and writes back byte for byte the same.
- The records:
  - `ProjectEntry` (`id: ProjectId`, the times as `Instant`)
  - `WorkspaceRecord` and `AccessRecord`
  - `Release` (`ReleaseId`, `ReleaseState`, `released_at: Instant`, `pr: PullRequestRef`)
  - `Sprint` (`SprintId`, `SprintState`, `release: ReleaseId`, start and end as `Instant`, `SprintReport`)
  - `Component` (`ComponentId`)
  - `InboxItem` and `Inbox`
  - `CoordinationRecord` with `Claim`, `Completion`, `WaitingEntry`, `Resolution`
  - `ProjectRecord`, except `meta`, which is ATM-934's
- New ID types in `ids.rs`: `ReleaseId`, `ComponentId` and `SprintId`, each with a parse step. The vocabulary's checks build the typed records.

Behavior: files atm wrote are unchanged (the CLI suite passes). Changes:
- Placement:
  - A malformed field is read as absent and kept in its place.
  - A field a record gains goes after the file's own fields.
  - In the coordination record, an entry that isn't an object is written as `{}`, and a hint that isn't text is dropped.
- A list's bad elements are dropped once the list changes.
- An ID that doesn't parse is read as absent:
  - A project entry's bad ID gets no logo address.
  - A release PR number that isn't an integer isn't listed.
  - A sprint's release that isn't an ID is no longer reported by `atm db doctor`. That, and naming malformed fields in general, is ATM-936.

Left as text on purpose, for ATM-932 and ATM-925:
- Inbox item IDs, task keys, agents, branches and worktree paths.
- Component review mode.
- Sprint `due` and release `target` dates.

Checks: clippy is clean, 2229 tests pass, the repository checks pass (838), and the CLI suite has 0 failures.
