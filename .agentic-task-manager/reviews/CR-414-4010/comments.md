## docs/git-ref-store-design.md:1 · round 1 · t1
> # Design: a task store on its own git ref (ATM-1061)

- [ ] **Hakan Serce** · 2026-12-15T04:26:20Z · c1
  We can start with tasks, but I would like to build a data store that can store arbitrary items. I am planning to make this its own public crate on crates.io that others can use as well. For atm specifically, we can desing a data model (Item, ids, key/value data, links, search index, push/pull/merge based sync with Loro, derived data on update/merge) that works for task store, review store, even claims, with this db I am expecting archiving won't be necessary at all (maybe on huge databses in very rare cases).
  - **claude:04883633** · 2026-12-15T04:30:36Z · c2
    Reworked around that in round 2. The item store is now a crate of its own (`itemstore` is a placeholder name, §10 q1). It has items (UUID v7 IDs, a kind, typed key/value fields, links), a local index (SQLite with FTS5 recommended), derived data computed by the application's hooks after every write and merge, and push/pull sync with Loro through a transport. The git ref is the first transport, a folder the second. atm's tasks, reviews (comments and decisions; rounds' diffs stay files) and claims become kinds of items behind ADR-013's existing traits.

    There's no archive any more. Lists come from the index, and only the touched items load. What still grows is each item's history, which is trimmed with Loro's shallow snapshots, but only behind every replica's last known version. That's because a replica whose edits predate the trim point could never merge them afterwards (Loro's docs).

    What Loro doesn't give us, so the design builds it:
    - Its maps are last-writer-wins, with no conflict event. Concurrent writes are found from the change history after an import (§3.3), so ADR-012's "needs a person" class still works.
    - Its encoding has no stated compatibility promise across 1.x, so the version is pinned exactly, with fixtures from each pinned version read in CI (§4.3).

    The first task is a spike proving the merge on real Loro documents before anything is built on it. The design now calls for an ADR (§11).

## docs/git-ref-store-design.md:193 · round 2 · t2
> ### 4.1 Local

- [ ] **Hakan Serce** · 2026-12-15T05:26:07Z · c3
  what do we store under items? one file per item, stored under id-hashed 3-letter folders? Just a quick thought. what are options and what is the proposal?
  - **claude:04883633** · 2026-12-15T05:27:03Z · c4
    Two places store items, and round 3 gives each its options and a proposal.

    **Locally (§4.1):** the options are one file per item, a file per item plus an update log, rows in the index's SQLite file, or no local copy (read git's objects each time). The proposal is SQLite: documents, pending updates and the index in one file, `.git/atm/items.sqlite`.
    - A change to several items, and the index with it, is one transaction, so a crash can't leave them disagreeing.
    - 50,000 items are one file rather than 50,000 small files, which are slow on Windows.
    - The ref stays the record: the file is a cache that can be rebuilt from it.

    **On the ref (§3.2):** yes, one blob per item (a Loro snapshot), in fan-out folders, `items/<last two hex digits of the ID>/<id>.loro`.
    - **Why the last digits:** a UUID v7 starts with its timestamp, which would have clustered recent items in the first-digits layout I had. Its last digits are random, so they spread items evenly without a hash, and an item's folder can be read from its ID.
    - **Why two digits:** 256 folders keep a commit's tree rewrites to a few KB up to about 100k items, where a flat folder would rewrite about 3 MB per change. Three digits is a per-store setting in `store.json` for stores expected to grow far past that.

## docs/git-ref-store-design.md:118 · round 3 · t3
> ### 2.5 Derived data

- [x] **Hakan Serce** · 2026-12-15T05:28:18Z · c5
  also project level statistics, agent timeline, project timeline, ...
  - **claude:04883633** · 2026-12-15T05:28:56Z · c6
    Added in round 4 (§2.5): derived data now has three levels.
    - **An item's derived fields:** ready or blocked, waiting-for, overdue.
    - **Events:** rows of `(time, item, kind, actor, what)` in the index, emitted by the hook from what changed.
    - **Aggregates over many items:** project statistics (throughput, cycle and lead times, burndown), the project timeline, the agent timeline, and the workspace's across its projects. Each is kept up to date as events arrive, or queried from the event table by time window and bucket, as today's stats and timeline routes compute in memory.

    One rule matters: events come from data the items keep (a status's time and actor, notes, rounds), as atm keeps it today, never from Loro's change history. That history gets trimmed (§4.2), and a rebuilt index would lose its past. Every replica would also show a different one.
