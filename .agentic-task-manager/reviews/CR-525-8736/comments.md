## docs/layered-architecture.md:338-339 · round 1 · t1
<!-- origin d32b9fe920072177534f1eb63022cab078472fb4 docs/layered-architecture.md:338 -->
> **The items store (ATM-1081, ADR-017):** `store = items` in the project's config keeps the tasks as sidedb items in
> the clone's sidedb repository (the database `store.database` names, `atm` by default), never in the working tree: atm-db's

- [x] **Hakan Serce** · 2026-12-22T16:54:48Z · c1
  Is this stale? What is items store? It is sidedb
  - **claude:1e915263** · 2026-12-22T16:55:24Z · c2
    It isn't stale. "The items store" is the sidedb store this task adds. I named it after its config value, `store = items` (ADR-017 §1 and the design's §2.2 chose `items` for both `store` and `reviews`), and after atm-db's `ItemsStore`. The paragraph describes what it keeps in sidedb, and it is current as of ATM-1081.

    The name does hide that it's sidedb, though. Two options:
    1. **Docs only:** call it "the sidedb store" in the docs and keep `store = items` as the config value. The paragraph would open "**The sidedb store** (`store = items`, ATM-1081, ADR-017)", and the other mentions would follow.
    2. **Rename it in the code too:** `ItemsStore` becomes `SidedbStore`. I'd also change the config value to `store = sidedb` and `reviews = sidedb`, which means amending ADR-017 §1. Nothing is released with `items` yet, so no migration is needed.

    I'd do 2 now, before ATM-1084 and the others build on the name. Which do you want?
    - **Hakan Serce** · 2026-12-22T17:01:29Z · c3
      It is sidedb, items is the stale previous name. Fix it everywhere
      - **claude:1e915263** · 2026-12-22T17:07:18Z · c4
        Done in `6a01faa`, in a new round:
        - `store = sidedb`, `StoreKind::Sidedb`, and atm-db's `SidedbStore` in `sidedb.rs`;
        - the docs, ADR-017, the CLI test and the open sidedb tasks' descriptions now use the new name.

        "Items" stays only where it means sidedb's own items.

## crates/atm-db/src/sidedb/record.rs:24 · round 2 · t2
<!-- origin d32b9fe920072177534f1eb63022cab078472fb4 crates/atm-db/src/items/record.rs:24 -->
> pub struct StoredItem {

- [x] **Hakan Serce** · 2026-12-22T17:14:20Z · c5
  I thinj there might be something completely off or stale here. Why are we modeling the generic Item and not modeling our specific tasks like task review sprint etc using sidedb schemas?
  - **claude:1e915263** · 2026-12-22T17:15:11Z · c6
    Part of it is stale, yes. Here is where it stands.

    **What is typed already.** sidedb's schema has a kind for each thing we keep: `task`, `project`, `status`, `sprint` and `release`, each field typed (scalar or text), with `depends_on` and `in` links (`sidedb/schema.rs`, built from atm's JSON Schemas). Reviews are not in this store. They get a store of their own on sidedb in ATM-1084, behind the review store's interface (ATM-1080).

    **What is generic, and why.** Between sidedb and atm's rules, this file goes through untyped JSON: `StoredItem` (an item as a JSON map), `ItemShape` and `WritePlan`. The cause is the `Store` trait, whose unit is still the whole `ProjectRecord`, as json-git's is:
    - reading assembles the full record from every item;
    - a change hands the rules the whole record and diffs it back into item writes.

    That was the shortest way to put sidedb under the existing rules. It is not the model sidedb is for: a status change should write one field of one task item, and a read should not rebuild every task.

    **Proposal**, in two steps:
    1. **Now, in ATM-1081:** replace the JSON maps with typed conversions per kind: `Task` ↔ task item, `Sprint` ↔ sprint item, `Release`, `Status` and `ProjectInfo` likewise, each written field by field against the schema. `StoredItem`, `ItemShape` and `split`/`object_of` go. The store still implements the whole-record `Store` trait, so the rules do not change in this task.
    2. **A new task:** writes per item. The `Store` trait gets per-task changes (set a status, add a task, edit fields), so the rules write only what they change, and the record diff goes. It touches every rule's write path and the json-git store, so it is too big to fold into ATM-1081.

    Should I do step 1 now and add step 2 as a task in this sprint? Or would you rather go straight to step 2 here?
    - **Hakan Serce** · 2026-12-22T17:17:31Z · c7
      Do both now
      - **claude:1e915263** · 2026-12-22T17:19:14Z · c8
        On it: I've parked ATM-1170 and am doing both here. I'm starting with step 1, typed items. One choice in step 2 is yours.

        **Step 1, now.** The store keeps each item as what it is:
        - a task item as a `Task`;
        - a sprint as a `Sprint`, a release as a `Release`, a status as a `Status`, the project item as `ProjectInfo`.

        Each is decoded from sidedb's item against the schema, and written back the same way. A feed update replaces only its own item in the record, instead of reassembling all of them. `StoredItem`, `ItemShape` and the JSON maps go.

        **Step 2, how the rules say what they changed.** Today every rule changes `ChangeData`'s whole record: about 250 places, `work.tasks()` and `work.record` across atm-lib. Two ways:
        1. **(recommended)** The rules keep writing as they do. At the end of a change, the store compares each typed `Task` with the one it holds (plain `==`, no JSON) and writes only the tasks, and the meta items, that differ. That is the per-item write, and the JSON diff and the full reassembly go. Cost: one comparison per task per change, microseconds even at 10,000 tasks.
        2. `ChangeData` gets a tracked API (`task_mut(id)`, `add_task`, `remove_task`, `meta_mut`) that logs what was touched, the store writes from that log, and the 250 places move to it. The log is exact, so nothing is compared. It is a much larger change across atm-lib, and the json-git store gains nothing from it.

        I'll go with 1 unless you prefer 2.
        - **Hakan Serce** · 2026-12-22T17:52:52Z · c9
          1
          - **claude:1e915263** · 2026-12-22T17:53:13Z · c10
            Thanks. Round 3 already does option 1 (`ccd3828c`):
            - the store holds each item typed, as a `Task`, `Sprint`, `Release`, `Status` or `ProjectInfo`;
            - at the end of a change it compares each with the one it holds (plain `==`) and writes only those that differ.

            The rules didn't change, and nothing more is needed for this choice. Round 3 is ready for you to look at.

## (the review) · round 3 · t3
- [ ] **Hakan Serce** · 2026-12-22T18:10:00Z · c11
  Anything else remaining?
  - **claude:1e915263** · 2026-12-22T18:10:45Z · c12
    Yes. Two items are still in this task's scope, and I'll do them in a round 4 unless you'd rather move them:

    - **Writes as atm's actor:** every write still uses sidedb's default author. The description asks for `RepositoryOptions::author` (or `Database::with_author`).
    - **Derived data:** `blocked`, the open comments and the events aren't in the schema yet. Only `ready` and `waiting` are. Nothing reads the others yet, but the description lists them.

    Two need your call:

    - **`cargo deny`** (ATM-1089) still fails on sidedb's tree, so CI's cargo-deny job is red on this branch. My proposal is unchanged: allow BSL-1.0 for `xxhash-rust`, and ignore the `heapless` 0.7 advisories, with a reason, until loro moves to postcard on heapless 0.8. I won't touch deny.toml without your approval.
    - **The whole CLI suite on `store = sidedb`** needs a converter for the fixtures, which is `atm db convert` (ATM-1086). Should the "Done when" clause move there? For now there is one CLI test on sidedb, plus the unit tests.

    These are known limits, or other tasks' work:

    - The two imports aren't one transaction, because sidedb assigns IDs only on import. Running the change again adds the links that are missing.
    - Tasks come back in the order they were created, and an empty meta list reads back as absent.
    - atm-api still opens one store per request, so ADR-017 §6's mutex isn't needed yet.
    - The merge's resolve rules are ATM-1082's.
    - **Hakan Serce** · 2026-12-22T18:15:45Z · c13
      Continue
      - **Hakan Serce** · 2026-12-22T21:04:05Z · c14
        can I get an update?
        - **claude:1e915263** · 2026-12-22T21:04:39Z · c15
          Round 4 is in (`ac5b0fb`, pushed), with both in-scope items from c12. I should have replied here when I opened it.

          - **Writes as atm's actor:** the sidedb store opens its handle `with_author` atm's actor (`Store::write_as`, passed by `Project::with_actor`). `create` writes as that author too. Without an actor, writes are the clone's git user.
          - **Derived data:**
            - `blocked` is CEL: a blocked status, or a to-do task waiting on a dependency.
            - `open_issues` is a store field written from atm's own rule. CEL can't apply that rule, because the latest comment that ticks or unticks *Issue* decides.
            - Events: `created`, `started`, `done` and `skipped`, from `KindSchema::event`, grouped by the task's sprint.

          The round's note has the details and the tests to look at. All checks passed: Rust tests, clippy, fmt and the full CLI suite.

          Two items still wait on you, from c12:
          1. **`cargo deny` (ATM-1089):** may I allow BSL-1.0 for `xxhash-rust`, and ignore the `heapless` 0.7 advisories with a reason until loro moves to heapless 0.8? CI's cargo-deny job stays red on this branch until then.
          2. **The whole CLI suite on `store = sidedb`:** may that "Done when" clause move to ATM-1086 (`atm db convert`, which converts the fixtures)?

          Nothing else is left in this task.
