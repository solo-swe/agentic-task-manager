+++
id = "01a29d3a-06bd-71b9-b91d-34e41e588736"
number = 525
title = "The task store on sidedb"
status = "approved"
tasks = ["ATM-1081"]
author = "claude:1e915263"
reviewers = []
baseline = "2bdd50ee05f7b2effc1db9df9bcdf5a75f1c0a0f"
created = 2026-12-22T10:09:15Z
updated = 2026-12-22T21:07:19Z
+++

The task store on sidedb 0.3.0 (A3, ADR-017): `store = items` in the project's config keeps the tasks as sidedb items in the clone, with no task file in the working tree.

**What to look at**

- `crates/atm-db/src/items.rs`, the `ItemsStore`:
  - It opens the clone's `GitRepository`, or an `InMemoryRepository` in tests.
  - Its snapshot reads the change feed since its last cursor.
  - `change(fn)` runs on the whole record, as for the JSON store. It then writes only the items that changed: one import of sidedb ops, then a second import that links the tasks it created.
  - `stamp` is the latest cursor, and `subscribe` follows the feed on a handle of its own.
  - It refuses a change to the archive (ATM-1083).
- `items/schema.rs` builds the schema from atm's JSON Schemas (`data_schemas.rs`, the one source):
  - Kinds: project, status, sprint, release and task.
  - A task's fields are the task schema's properties. The description is a text, everything else a scalar. What the schema doesn't know goes in `extra`.
  - Indexed fields: id, number, status, sprint, type, priority and started_by, plus `status_kind`, `key`, `collection` and `place`. Searched fields: name and description.
  - Derived fields `ready` and `waiting`, in CEL over the `depends_on` neighbors.
  - Each sprint has aggregates by status kind, over its tasks' `in` links.
- `items/record.rs` converts between a `ProjectRecord` and items:
  - `shapes` refuses a task without an ID, a duplicate task ID, or a listed entry without an ID.
  - `plan` turns the difference into set, unset, link, unlink and delete ops.
  - A status item holds its label and kind, so renaming a label touches no task (tested).
- New `Store::ready_tasks` and `Store::sprint_counts`, none by default:
  - The items store answers them from the query on `ready` and from the sprint aggregates.
  - atm-lib's ready rule (`query.rs`) and sprint list (`sprints.rs`) use them when given.
  - The rule still judges the candidates, because a dependency in another project, or a missing one, is its to decide.
  - MemoryStore can play such a store (`with_ready`, `with_sprint_counts`) for atm-lib's tests.
- `open.rs`: `StoreKind::Items`, and `store.database` in the config's file keys. The inbox stays files (ATM-1164), and the local record stays the claims store.
- `init.rs` `setup_without_files`: `atm db init` sets nothing up in git for a store with no task file (no merge driver, no hook), and writes the README.
- `jsongit.rs`: `write_inbox` moved into a free function, so the items store writes its inbox files the same way.
- `tests/scripts/items-store.test.mjs`, a project on items run as users run it:
  - init, add a sprint, add tasks with a dependency, list ready tasks, finish a task and see the next one ready;
  - the sprint's counts come from the aggregates;
  - there is never a tasks.json.
- Docs: `docs/layered-architecture.md` §3.2.

**Checks:** all Rust tests (3605) and the CLI suite (1086) pass, and clippy is clean.

**Not done here, and why**

1. **`cargo deny` fails on sidedb's tree:**
   - `xxhash-rust`'s BSL-1.0 license isn't in the allow list.
   - `heapless` 0.7.17 has unsound advisories RUSTSEC-2026-0574 to 0582. It comes in through postcard 1.2, which loro pins at 0.7.
   - The task leaves this to ATM-1089, so I changed nothing in deny.toml. Until then CI's cargo-deny job fails on this branch.
   - My proposal: allow BSL-1.0 (permissive and OSI-approved), and ignore the heapless advisories with a reason until loro moves to postcard on heapless 0.8. Your call.
2. **"The CLI suite passes on a project with `store = items`":**
   - The suite's scenarios and helpers write and read `tasks.json` directly. Running them on items needs a harness that converts each fixture first, which is `atm db convert` (A8, ATM-1086).
   - Here there is one CLI test of a project on items, plus the unit tests.
   - Should running the whole suite on items move to ATM-1086, or should this task get a fixture converter now?
3. Writes aren't yet authored as atm's actor (`with_author`). Every write uses sidedb's default author.
4. Events are left out of the schema, and so are the blocked and open-comments derived fields. Nothing reads them yet.
5. The two imports (the creates, then links to the new items) are two transactions, not one: sidedb gives a created item its ID only on import. A failure between them leaves the new tasks without their links. Rerunning the change adds them.
6. Tasks come back in creation order, and an empty meta list (`[]`) reads back as absent.
7. atm-api keeps one store per request, as today, so no mutex is needed yet (ADR-017 §6 can wait for a long-lived handle).
8. The merge's resolve rules are ATM-1082's.
