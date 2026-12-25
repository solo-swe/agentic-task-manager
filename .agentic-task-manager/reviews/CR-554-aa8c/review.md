+++
format = 2
id = "01a2af87-5c3d-72be-80bd-cc129e7caa8c"
number = 554
title = "The store answers settings and single tasks without reading every task"
status = "open"
covers = ["ATM-1329"]
author = "claude:1e915263"
reviewers = []
baseline = "3e6ac89aa4f1cdb52bc4b074d8273d8bfedbe8e2"
created = 2026-12-25T23:26:53Z
updated = 2026-12-25T23:26:53Z
+++

A command about one task on sidedb no longer reads every task. At 10,000 tasks on a release atm, a search goes from 0.65 s to about 45 ms. A todo transition goes from 0.95 to 2.5 s down to about 33 ms. A task's details, a status change and a note stay at about 30 ms.

## The store trait (atm-db `interface.rs`)
- The lean reads return a total `Result`, no longer an `Option` meaning a store that reads everything: `settings_record`, `read_tasks`, `tasks_naming`, `tasks_numbered`, `tasks_holding` and `highest_numbered`.
- Each has a default that answers in memory from `list_tasks` and `record`. A store that can read a task on its own overrides them.
- The memory store's `reading_lazily` mode is gone. Callers no longer ask which kind of store they have.
- `read_tasks`'s default looks ids up in a set (it was quadratic).

## The sidedb store
- `vocabulary()` comes from the settings when the snapshot isn't loaded, so asking for it no longer reads every task.
- `read_tasks` answers from the snapshot once it is loaded.
- `forget_reads()` resets both after writes.

## StoreView
- Its settings and vocabulary come from the base store's `settings_record`, not from a clone of the whole record.

## Callers (atm-lib, atm-cli)
- **Settings only:** list keys, palettes, `snapshot`, `inbox`, `references`, `edit`, `rename`, `releases`, `project key`, `project status`'s key and `sprint backlog` read `settings_record` or `vocabulary`.
- **The list's page:** reads its tasks with `read_tasks`, not with `get_task` one by one, which forced the full read.
- **Paging in memory:** `page_of` has already read every task, so it pages in memory instead of asking the store again.
- **The todo transition:** `todo_command` reads the one task (or the working copy the board shows) to learn its kind. It no longer builds every task's view.
- **Reading whole:** where the store keeps an archive (`ArchiveSupport::Kept`), these still read the whole record, as before: a change's `TaskScope` (the archive hint and moves need it) and an inbox item's tasks (`made_for`).

## To check
- The `Kept` guards in `changes/scope.rs` and `inbox.rs`: the archive is the reason, not the kind of store.
- `lazy_page` now takes the `only` filter.
- Tests that compared a lazy store with a whole one now compare a store keeping an archive with one that doesn't. The duplicate in `project/references` is deleted.

`atm project status` still takes 2.7 s at 10,000 tasks, because it works out every task twice. That is ATM-1330.
