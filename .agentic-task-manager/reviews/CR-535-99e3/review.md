+++
id = "01a2a0c1-7daa-71f3-9fd0-58154d5499e3"
number = 535
title = "Stores a: the collection as a task attribute, seen through store views"
status = "approved"
tasks = ["ATM-1179"]
author = "claude:1e915263"
reviewers = []
baseline = "0767a03396f266711a4316191c233e2ff9928202"
created = 2026-12-23T02:36:04Z
updated = 2026-12-23T02:57:48Z
+++

A task's `collection` is now one of its fields. A project's one store holds every item, and each collection is a filtered view of that store (ADR-020, replacing ADR-019 §3).

**What to look at**
- `atm-db/src/view.rs`: `SharedStore` and `StoreView`.
  - `filtered_view(collection)` makes a view.
  - A view keeps a filtered copy, rebuilt after its own writes, and `refresh()` makes it read the store again.
  - What it filters: the archive, ready tasks, problems, other working copies, and sprint counts (only for a collection with sprints).
- `atm-db/src/working.rs`: `ChangeData::part` and `absorb`, a view's change.
  - A change runs on the collection's items only.
  - A new item takes the view's collection.
  - The other collection's items are put back untouched.
  - Moving an item to another collection is refused.
  - The inbox's view can't change the settings. The counters are bookkeeping, not settings: the next number, the archive's count, and `next_id` (which is carried back, being store-wide).
- `atm-lib/src/project.rs`: `open_store(config, tolerant, git)` opens one store, and `collection_views` gives the two views.
  - `ProjectParts.store` and `other` are `StoreView`s.
  - After a write, `Project::change` refreshes the other view.
  - A working copy's store is wrapped in a view.
- jsongit (`jsongit.rs`, `collection_parts.rs`): one store over both files.
  - The files on disk are unchanged: items in `inbox.json` carry no `collection`.
  - `collection_writes` works out what goes to `inbox.json` and to each archive.
- sidedb: one store, with the collection routed per item and each collection's settings kept apart. `on_collection` is gone.
- The memory store holds the seeded inbox as items (`holding_inbox`), and `inbox_collection` and `empty_collection` are gone.
- `ProjectRecord::with_tasks`: the same record (its layout and the fields atm doesn't know) holding other tasks, so a file without `meta` is never written back with one.
- The task edit route finds a key's item in the tasks, else in the inbox, and edits it under that collection's policy.
- `atm doctor` reads the store's own problems (an `inbox.json` it can't read, or one still in its old shape) only when its own read of `tasks.json` found nothing, so a problem isn't reported twice.

**Checks**
- Rust tests: 3684 pass.
- Clippy and fmt are clean.
- The CLI suite passes.
- On the dashboard: svelte-check, the unit tests and the checks pass. The inbox, detail, kanban, tabs and cards e2e specs (90 tests) pass.
- The large-file benchmark is within its limits.

**Known, not this task's**
- `cargo make type-names` flags `Placed` (sidedb/record.rs) and `Written` (atm-review tests). Neither file is changed here.
- The coverage gate's floors are 100% for every crate, and untouched crates (atm-vcs, the app) are under them too.
- The sidedb lines still missed are paths that were already there: removed-item updates, `Debug`, opening in a real clone, and the follow loop.
