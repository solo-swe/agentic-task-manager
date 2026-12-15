# Spike: Loro carries sidedb, the item store (ATM-1065)

Step 1 of [sidedb's design](sidedb-design.md#7-implementation-in-order) (the item store, named sidedb in CR-422): a
throwaway program, outside atm's crates, that puts Loro through what the design needs from it before anything is built
on it. Its section numbers (§) are that design's; how atm uses sidedb is [atm's own design](git-ref-store-design.md).

**Result: go.** Every behavior the design relies on held, and 10,000 items cost well under a second to write, a
fraction of a millisecond to query and a few milliseconds to sync. What it showed changes nothing in the design, and
it settles three points the design left open (below, *What it settles*).

- **Loro:** `loro` 1.21.1 (`=1.21.1` in the spike's `Cargo.toml`), with its default features. SQLite through
  `rusqlite` 0.44 with its bundled SQLite and FTS5.
- **Measured:** on a Linux developer machine, a release build (`codegen-units = 4`). The 10,000-item figures are from
  the second of two runs, which agreed to within 20%; the 50,000-item ones from one run.
- **The code:** about 480 lines, one `main.rs`, kept in `spikes/loro-item-store/` (below, *The spike's code*).

## What it tried

One Rust program, run once, in two parts. Part 1 runs five checks on small items. Part 2 builds a store of 10,000
items (or 50,000) and times it. Both play the parts the design gives the crate (§1): items as Loro documents, an index
in SQLite, and a sync between replicas. They use no git and no network: the second replica is another document in the
same process, standing in for the remote a transport would reach.

```mermaid
flowchart LR
  subgraph p1["Part 1: the checks"]
    A1["replica A<br/>a LoroDoc, peer 1"] <-- "updates, both ways<br/>(export, import)" --> B1["replica B<br/>a LoroDoc, peer 2"]
    A1 & B1 --> F["concurrent writes found<br/>(the JSON of each side’s changes)"]
  end
  subgraph p2["Part 2: 10,000 items"]
    D["10,000 LoroDocs<br/>(this replica)"] -- "a snapshot each, and its index rows<br/>one transaction" --> S
    S[("SQLite file<br/>items: snapshot, version<br/>fields: kind, status, sprint, deleted<br/>search: FTS5 on title, description")]
    S -- "load: import a snapshot" --> D
    Q["queries by field<br/>and full text"] --> S
    D <-- "sync: only the items<br/>whose versions differ" --> R["10,000 LoroDocs<br/>(the other replica)"]
  end
```

**How it used Loro.** Each item is one `LoroDoc`, as §2.1 has it:
- a root map `fields` (kind, title, status, sprint, and a `deleted` tombstone), where the last writer wins;
- a root text `description`, merged character by character.

Each replica has its own peer ID (`set_peer_id`), and every change is a `commit()`. Loro's binary formats carry the
data:
- a **snapshot** (`ExportMode::snapshot()`): the whole document, which a new replica starts from and which SQLite
  stores;
- **updates** (`ExportMode::updates(&their_version)`): only the changes the other replica lacks, found from its version
  vector (`oplog_vv()`). A sync is each side exporting the updates the other lacks and importing the other's;
- a **shallow snapshot** (`ExportMode::shallow_snapshot(&frontiers)`): the document with its history trimmed before a
  version, for §4.2.

To find concurrent writes, it reads Loro's history as JSON (`export_json_updates_without_peer_compression`): each
side's changes since the two replicas last agreed, with each map key they wrote. A key written on both sides is a
concurrent write.

**How it used SQLite.** One file, as §4.1's option C proposes, with three tables:
- `items`: each item's ID, its Loro snapshot and its version vector, encoded. This is the replica's copy of the
  documents. A command loads one item by importing its snapshot.
- `fields`: the indexed fields (kind, status, sprint, deleted), with an index on status and sprint. Lists and filters
  are plain SQL on it and never open a document.
- `search`: an FTS5 table of each item's title and description, for full-text search.

In the spike, the file is a temporary one, deleted when the program ends. In the design (§4.1), it is
`.git/atm/items.sqlite`:
- **Not a ref, and not in the working folder.** It sits in the clone's common git folder, shared by every worktree,
  so `git status` never shows it, it is never committed, and an agent or a person sees it only by looking inside
  `.git`. atm reads and writes it, as it does the task file today.
- **Not the record:** the ref `refs/atm/data` is. The file is a local cache of the ref, plus the changes not yet
  committed to it. Each write commits to the local ref right after its transaction, so the file can always be
  rebuilt from the ref: deleted, it is made again on the next command, and its index tables are derived data in any
  case.
- **Outside git** (another application using the crate), there is no ref, and the file is the replica itself.

A write puts an item's snapshot and its index rows in **one transaction**, so the documents and the index can't
disagree. After a sync, only the items that changed are rewritten and re-indexed. The fields and the text come out of
the Loro document (`get_map("fields").get(…)`, `get_text("description")`), as §2.4's index would.

## What held

Each check makes two replicas from one snapshot, changes them apart, then syncs both ways.

| What | What it did | Held |
|---|---|---|
| **Concurrent writes found** (§3.3) | Both sides set `status`; one side set `title`, the other `priority`. The sync reports one concurrent write, `status`, with both values and the kept one; `title` and `priority` merge clean. A write of the same value on both sides is reported as nothing (Loro records no change for it), and once synced, a later write isn't concurrent. | yes |
| **Text merged** | One side prefixed the description, the other appended to it. Both edits are kept: `Design: The page signs people in. With a password.` No concurrent write is reported for text. | yes |
| **A deletion merged** | One side set the tombstone (`deleted: true`), the other renamed the item and edited its description. All three changes are kept, nothing is reported (they are different fields), and the index leaves the item out. | yes |
| **A shallow snapshot** (§4.2) | An item with 2,000 changes (a 9,082 B snapshot) trimmed at the version both replicas had: a 452 B shallow snapshot. A third replica made from it (`is_shallow()` true), then all three edited and synced with each other, and converged. | yes |
| **The trim's catch** (§4.2) | An edit made on a copy from before the trim, imported into the shallow replica: refused (`Required history was trimmed by the incoming shallow snapshot or by this document's shallow root`), and the document is unchanged. | yes, as the design expects |
| **A corrupt blob refused** | Four bad blobs (one byte flipped, cut in half, garbage behind Loro's magic bytes, empty): `import` refused each with an error and left the document and its version unchanged; `LoroDoc::decode_import_blob_meta(bytes, true)` refused each before any import. The good blob still applied after them. | yes |

**Finding the concurrent writes** is the part §3.3 called the riskiest. It takes one call per side: with `before` (this
replica's version) and `theirs` (the remote's), `export_json_updates_without_peer_compression(&theirs, &before)` gives
the changes only this side made, and swapping the two gives the remote's. Each change's ops name their container
(`cid:root-fields:Map`) and, for a map, the key and the value written (`JsonMapOp::Insert { key, value }`, or
`Delete { key }`). A key in both lists is a concurrent write. The cost is paid only for items that changed on both
sides.

## Measured

Items like a task: a title of 6 words, a description of 80, a status, a sprint, and four changes each. Documents,
their versions and the index in one SQLite file, as §4.1's option C proposes: a table of snapshots, a table of the
indexed fields (with an index on status and sprint), and an FTS5 table of title and description.

| | 10,000 items | 50,000 items |
|---|---|---|
| Write every snapshot and its index rows, one transaction | 226 ms | 1.2 s |
| Load every document from SQLite (import each snapshot) | 67 ms | 336 ms |
| Load one document | 0.1 ms | 0.1 ms |
| Query by field (`kind = task`, status to do or in progress, in one sprint, not deleted) | 0.1 ms | 0.4 ms |
| Full-text query (FTS5, `loro AND replica`, which matches most items here) | 0.4 ms | 1.8 ms |
| Sync: 20 items changed here, 20 there, 5 of them on both sides; the 35 exchanged, merged, their concurrent writes found (5), their snapshots and index rows rewritten | 7 ms | 28 ms |
| A snapshot, on average | 1,179 B | 1,179 B |
| Snapshots in all | 11.8 MB | 59 MB |
| The SQLite file | 22.4 MB | 112 MB |

- **Lists never load documents:** they read the index, so a command's cost doesn't grow with the finished tasks
  (§4.2's case for no archive).
- **The sync** here compares each item's stored version with the other replica's, all in one process. It leaves out
  the transport: git's tree diff (§3.2) names the changed items without looking at the others, so most of the 28 ms
  at 50,000 items is the scan the git transport doesn't need.
- **The SQLite file is twice the snapshots:** the full-text index of 80-word descriptions is most of the rest. A
  snapshot holds its description's text and history, so the description is stored twice (in the snapshot and in the
  FTS table); FTS5's external-content tables would store it once, at the cost of reading the text from the document.

## What it settles

1. **Who wins a concurrent write.** Loro's map keeps the write with the higher Lamport time and, when equal, the one
   from the higher peer ID: the spike's two replicas kept peer 2's value both ways round. With a random peer per
   process (§3.4), which side wins is arbitrary. So the kept value means nothing to a person, and the rules decide
   what a concurrent write becomes (§3.3, ADR-012 §6), as the design has it.
2. **Trimming has to wait for every replica, as §4.2 says.** An edit anchored before the trim is refused outright, not
   merged in part. The refusal leaves the document as it was, so a replica that falls behind gets an error it can
   report, never a corrupted item.
3. **A blob can be checked before importing it.** `decode_import_blob_meta(bytes, true)` reads a blob's header and
   checks its checksum without a document, and refused every bad blob. The store should run it on everything a pull
   brings, before the import, and report the item whose blob is bad.

## What it didn't cover

- **The git transport:** the cost of writing blobs, trees and commits for a sync, and of git's tree diff. That's
  S10 in [the plan](sidedb-design.md#72-the-tasks-s1-to-s11), measured when it is built, in
  sidedb's own repository (ATM-1066).
- **Windows:** measured on Linux only. The spike keeps everything in one SQLite file, which is option C's reason for
  being (§4.1); Windows' costs are in files and processes, which this design avoids.
- **Bad blobs beyond four kinds:** not fuzzed. A fuzz test of `import` belongs in the crate's tests.
- **Long-lived items:** each item here has four changes. A 2,000-change item's snapshot was 9 KB, and 452 B after
  trimming.

## Loro's encoding (§4.3)

Loro's documentation promises no compatibility of its binary encoding across 1.x versions. The spike changes none of
§4.3's answers: pin `loro` at an exact version, keep documents each pinned version wrote as test fixtures that every
upgrade must read, and record in `store.json` the version that wrote the store. The JSON export
(`export_json_updates`), which the spike used to find concurrent writes, is a second way out besides §4.4's export.

## The spike's code

Kept, as it ran, in [`spikes/loro-item-store/`](../spikes/loro-item-store/README.md): a workspace of its own, outside
atm's, that CI never builds. `cargo run --release --manifest-path spikes/loro-item-store/Cargo.toml -- 10000` runs it
again.

Its five checks also become sidedb's first tests (S2, S5, S7 and S9 in the plan), written against
the crate's API rather than Loro's directly: concurrent writes found, text merged, a deletion merged, a shallow
snapshot then a sync, and a corrupt blob refused.
