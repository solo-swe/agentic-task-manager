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
