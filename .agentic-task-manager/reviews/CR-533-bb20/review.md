+++
id = "01a2a033-1e54-7158-a38a-921b682fbb20"
number = 533
title = "The inbox on sidedb: the same database, its own collection"
status = "open"
tasks = ["ATM-1164"]
author = "claude:1e915263"
reviewers = []
baseline = "76b228ea9f1cb5a917012b1aae35d4232b3c1fbb"
created = 2026-12-23T00:00:34Z
updated = 2026-12-23T00:00:34Z
+++

On a project with `store = sidedb`, the inbox is now the same database's `inbox` collection, as ADR-019 §2.3 says. Before this, it stayed in `inbox.json` beside the database.

**How it works**
- **One store per collection, on the one database:**
  - `SidedbStore::open(config, collection)`; atm-lib opens sidedb for both collections.
  - An item's own `collection` field says whose it is: task, status and settings items have one; sprints and releases belong to the tasks.
  - Each store reads and writes only its own items. The other collection's items are kept beside it and never written, deleted or planned over.
- **An empty inbox** has the tasks' `format` and `key`, as the JSON store's empty collection does, so its first item is `DEM-IN-1` from its own counter. Its settings item (`collection: inbox`) is written with its first item.
- **`from` is a link** (new `from` relation on the `task` kind) from a task to each task UUID in its `from`. It may reach an item of the other collection, so an inbox item's tasks can be read from its other end. An item of before (`IN-7`) names no item and gets no link. atm still reads `from` from the task's field, unchanged.
- **Derived values stay in their collection:**
  - The ready query is filtered by `collection`.
  - The sprint aggregates count only `tasks` (an inbox item has no sprint anyway, but the rule now says so).
  - The inbox store gives no sprint counts.
- **No inbox archive on sidedb:** a decided item stays (the store's `NotNeeded`, as for tasks).

**To check**
1. **The schema's first version changed:** a `from` link, and the aggregates' `collection` filter. No project uses sidedb yet (the CLI suite on sidedb waits on ATM-1086 and ATM-1089), so there is no lens. Say if you want one.
2. **The done-when's "inbox scenarios pass on sidedb":** the scenarios set up `tasks.json` and `inbox.json`, so they can't run on sidedb as they are. That is the CLI suite on sidedb (ATM-1086, waiting on you). Instead:
   - `sidedb-store.test.mjs` runs the inbox's flow on a sidedb project: add, a note in the thread, inject into a task (whose `from` names the item and is read back on the item), discard, list, and no `tasks.json` or `inbox.json` written.
   - The unit tests cover the rest on in-memory replicas: the two collections on one database, each write leaving the other's items, keys, conversation and notes, the `from` link, the ready tasks and the counts.

**Tests**
- clippy is clean.
- Rust: 3671 passed.
- CLI suite: 1090 passed, 0 failed.
- Repository checks: 1104 passed.
