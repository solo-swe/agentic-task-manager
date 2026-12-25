+++
format = 2
id = "01a2aefb-4396-759d-a242-c56c73e4b4b9"
number = 547
title = "The 50,000 row of the sidedb benchmark, writes and reads in batches"
status = "approved"
covers = ["ATM-1301"]
author = "claude:1e915263"
reviewers = []
baseline = "a739e85e154044b395838d221d0e06e486518c8a"
created = 2026-12-25T20:53:52Z
updated = 2026-12-25T21:43:23Z
+++

The sidedb benchmark's 50,000 row, and the batching that made it possible (your call: atm writes in reasonably sized batches; no ask of sidedb).

## What was wrong

The 50,000-task convert failed with SQLite's "too many SQL variables". SDB-IN-19 blamed sidedb, but the statement came from atm:
- The convert writes the project as one change set creating 50,000 tasks.
- Before writing, the change-set path reads every task it names to see whether it is already stored. It did that with one `is_in("id", …)` filter holding all 50,000 IDs.
- `lazy::read_tasks` had the same shape.

## The change

- **Reads by ID in batches of 500:** `lazy::task_items_with`, used by `read_tasks` and by the change-set path, for the tasks it names and for the ones they link to.
- **Imports in batches of 1,000 lines:** `write_lines`. An import gives one ID per line, an update's being its own item's, so the batches' IDs concatenate in line order. A new atm-fs test pins this down, and `import`'s doc now says it.
- **`link_lines` no longer quadratic:** grouping each item's link ops used a linear search over the items so far (about a billion comparisons at 50,000); it now uses a map.
- **docs/sidedb-benchmark.md:** the 50,000 row and what it says.
  - Converting takes 65 s.
  - A status change takes 0.31 s, against 3.41 s on the files store.
  - Sharing is faster on sidedb (3.64 s against 4.38 s).
  - Search grows faster than the project on sidedb: 19.1 s against 7.3 s. That's the first thing to look into.

## Tests

- atm-db: a write of 2,007 tasks, each depending on the one before, so imports and links cross batches; every task and every link is kept.
- atm-fs: an import of an update and a create gives an ID for each line.
- atm-db and atm-fs: all 531 tests pass.
