+++
id = "01a28df7-5c13-70af-b97e-a517aaf91474"
number = 472
title = "ATM-1078: atm-lib off the JSON store's internals"
status = "approved"
tasks = ["ATM-1078"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T11:02:08Z
updated = 2026-12-19T19:06:46Z
+++

A2b of atm on sidedb: atm-lib names no file of the JSON store. No atm-lib file uses `atm_db::jsongit` now (`grep -rn jsongit crates/atm-lib/src` finds nothing). No behavior change was intended.

## Four increments
1. **The model rules, into atm-common.**
   - A status kind's progress is `Progress` (NotStarted < Underway < Finished). It was the merge driver's `kind_rank -> u8`, and it is now an ordered enum that both the merge driver and the board's worktree copies use.
   - `suggested_key` moved beside `valid_project_key`.
   - The phases-to-sprints rule is `atm_common::phases`. The migration's "staged, not committed" wording stays in atm-db.
2. **Where a project is on disk: `atm_db::folder`.**
   - `ProjectFolder` (its root, with the task folder checked, I6), plus `project_root`, `main_worktree` and `check_task_folder`, moved from `jsongit::paths`.
   - The task folder holds more than the task store's files (reviews, inbox), so finding it belongs to no single store.
   - The registry takes a `ProjectFolder`, not the JSON store's `Paths`.
3. **The logo and the task folder's README** are top-level in atm-db (`atm_db::logo`, `atm_db::readme`). The path normalizer is `atm_common::pathtext::normalize`.
4. **`StoreMaintenance` moved into atm-db** (`jsongit::maintenance`, exported at the crate root).
   - It is built from a clock, processes and git, and `project.store_maintenance()` builds it.
   - It gains `track_reviews()`: the first review's `.gitattributes` line, which `atm review create` used to reach into `jsongit::setup` for.
   - `merge_store_file` merges the inbox and the task files.
   - atm-lib keeps the merge driver's routing (a review's files go to atm-review, and the base branch's IDs come through atm-vcs). It also keeps the re-exports the CLI uses.

## To check
- The review merge line is now added through `store_maintenance()`, so only for a JSON-store project with a folder. That is every project today: `StoreKind` has one kind, and a memory project has no folder, so it was skipped before as well.
- Each test moved with the code it tests, and a few cases were added: a linked task folder refused by every maintenance operation, the README written once by the setup, a merged inbox that can't be written, and an archived task's phase.
