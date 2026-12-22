+++
id = "01a29ef8-26af-7044-9e18-5ea49b4fc2ef"
number = 528
title = "The inbox moved into its collection"
status = "approved"
tasks = ["ATM-1170"]
author = "claude:1e915263"
reviewers = []
baseline = "09b3f3d34ec44ca4ff8e6f97fbb25cecfd71bce9"
created = 2026-12-22T18:16:32Z
updated = 2026-12-22T21:09:03Z
+++

The inbox moved into its collection (ADR-019, docs/inbox-as-tasks-design.md §6, §7 and §10.3). `inbox.json` and `inbox-archive.json` are now task files of the `inbox` collection. An item is a task, and `atm inbox …` works on that task.

The range includes two commits that aren't this task's: `ccd3828` belongs to ATM-1081 (CR-525 round 3), and `779e37f` is review files. Skip both. This task's commits are `fa8d93c`, `0580f0d`, `571abb4` and `75018f7`.

**What to look at, in commit order**

1. **Keys and task commands on a collection** (`fa8d93c`):
   - A task key carries its collection (`ATM-IN-5`), and references resolve by that infix.
   - `Project::on_collection` and `working_on(collection, f)` run commands on a collection.
   - `atm task … --collection inbox` works.
2. **An item as a task, and back** (`0580f0d`, atm-common's `inbox/item/as_task.rs`):
   - The item's first line is the task's name, its text the description, and `from_project` is kept.
   - Injected sets `completed_at` and `completed_by`. Discarded sets `skipped_at`, with the reason as an outcome note.
   - Every reply is a comment, so `rN` is `cN`. A note is a thread with no issue, a question an issue thread, and an answer a reply to it (`issue_of`).
   - An item's tasks are the tasks whose `from` names it.
3. **The inbox is the collection** (`571abb4`):
   - atm-lib's `inbox.rs` runs the inbox's moves (add, edit, discard, restore, inject, reply) as task changes on the collection.
   - `atm db migrate` (`jsongit/migrate/inbox.rs`) rewrites the old files item by item, numbers and keys kept. It copies the tasks' `format` only when they have one, so a keyless project's inbox stays readable.
   - The CLI scenarios moved to the task shape. A new `{"$subset": …}` file match keeps their expectations readable.
4. **The stores keep no inbox of their own** (`75018f7`):
   - Gone: `Store::inbox`, `ChangeData`'s inbox copies, atm-db's `inbox_merge.rs` (420 lines), and doctor's old item checks.
   - An inbox still in its old shape (`items`) is read as an empty collection and never written over. Its store reports it as a file problem, which `atm doctor` names as an error until `atm db migrate` runs.
   - The merge driver merges the inbox files as task files:
     - The base-branch IDs are read from the inbox's own files (`collection_files`).
     - A collection with a key infix numbers its tasks in every format. Two items given one number get two numbers, the old key kept as an alias (`ATM-IN-5`, or `IN-5` without a project key), as the old inbox merge did.

**The migration on this repository's inbox:**
- I ran `atm db migrate` on a copy, in a scratch folder with a scratch home.
- All 68 items were kept, with their numbers, states, texts, replies (as comments) and reasons.
- `atm inbox list --state injected` on the copy lists every item with its tasks and their statuses, under `ATM-IN-…` keys.

**Checks:** nextest (3651), clippy, fmt, the full CLI suite and the repository checks (1105) all pass.

**Left on purpose:**
- **This repository's inbox is still in the old shape** until you run `atm db migrate` here. Until then `atm inbox list` shows nothing and `atm doctor` reports an error. I don't run migrate in this repo.
- **The item view and the inbox routes stay until ATM-1172:**
  - `InboxItem`, `ShownItem`, the `/inbox` routes and the dashboard's inbox page stay. They are built from the task.
  - atm-common's `inbox` module stays for that view and for the migration, which reads the old shape.
  - `MemoryStore::with_inbox` stays as a test seed, which the project opens as the collection.
- **The triage skill is unchanged:** its commands and their output kept their names and shape. The agent sandbox is still owed before the release PR.
- **An older atm refuses the new files:** they have no `items` list, so it fails with "the inbox: no list of items" rather than misreading them.
