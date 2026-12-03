+++
id = "01a235f0-5e52-779c-b6fe-eddcb746fe10"
number = 249
title = "atm task delete, with tombstones the merge driver keeps"
status = "approved"
tasks = ["ATM-862"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T08:47:54Z
updated = 2026-12-02T16:06:18Z
+++

`atm task delete`: tasks removed for good, staying removed across merges.

## What changed
- **atm-lib `delete_tasks`** (`crates/atm-lib/src/delete.rs`): removes tasks from the working tasks or the archive, under the task file's lock. Refused, nothing deleted, every reason listed: a task in progress, one with a live claim, one another task waits for (here, archived, or in a registered project by `<project id>:<UUID>`), and without `--force` one with history (a commit, commits, code reviews, a PR, notes). Each deletion leaves a tombstone in `meta.deleted` (`id`, `key`, `at`, `by`); `meta.next_number` stays past it.
- **The merge driver** (`atm-db`): `meta.deleted` merges as a list (a union); a tombstoned task is dropped from the merge though the other branch changed it, with no conflict; a live task the other branch gave a deleted task's number moves to a free one, its old key an alias, reported in `meta.renumbered`.
- **CLI:** `atm task delete <ids>… [--force] [--agent]`, `--json`, `--dry-run`. It's a person's decision: no skill pre-approves it (`skills/claude-code.json` unchanged), and `docs/agent/commands.md` says only on the user's word, else skip.
- **Schema:** `meta.deleted` (`DeletedTask`).
- **The dashboard:** a deleted key in an old note already shows as plain text (a key the page doesn't know isn't a link), so nothing changed there.

## Tests
atm-lib: deleted with its tombstone and number kept; archived; several at once and repeated; each refusal alone and together; a task deleted with the one that waits for it; `--force`; unknown and none. Merge: a tombstoned task stays deleted though changed on the other branch (both ways), deleted on both once; a task given a deleted number moves. CLI scenarios (`delete.json`). clippy, fmt, the crates' tests and the whole CLI suite pass.

## Not here
`CHANGELOG.md`'s entry comes with the release's.

## To check
Once this ships, ATM-847 to ATM-856 (moved to corridor) can be deleted with `atm task delete ATM-847 … ATM-856` (ATM-848 to ATM-856 have no history; check ATM-847's notes).
