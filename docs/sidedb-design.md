# Design: sidedb, an item store synced with Loro over git

- **Status:** draft for review with Hakan, 2026-12-15. Split from atm's design in CR-422: this document is sidedb on
  its own, and seeds its repository, `solo-swe/sidedb` (A0 in
  [atm on sidedb](git-ref-store-design.md#51-atms-tasks-a0-to-a12)). How atm uses it stays in atm's repository, in
  [atm on sidedb](git-ref-store-design.md).
- **From:** atm's item store (ATM-1061, rounds 1 and 2, reviewed in CR-414), and the spike that proved Loro carries
  it ([its report](item-store-spike.md), ATM-1065, CR-422).
- **First user:** atm, for its tasks, reviews and claims. The examples below are atm's, but nothing in sidedb knows
  about them.

## 1. Summary

sidedb is a data store for **items**, in a Rust crate of its own:
- **Items:** each has an ID, a kind, key/value fields and links to other items.
- **History and merging:** each item is a Loro document, so its history is kept and two replicas' changes merge.
- **Querying:** a local index answers lists, filters, link lookups and full-text search without loading every item.
- **Derived data:** the application's own rules compute it after every change and every merge, never stored in the
  documents.
- **Sync:** push, pull and merge through a transport. A git ref is the first transport, so a repository's data
  travels with it without ever being in its working tree. A folder is the second, for tests and for replicas sharing
  a disk.

```mermaid
flowchart TB
  App["an application (atm, …)<br/>its kinds, rules and hooks"] --> S
  subgraph crate["sidedb"]
    S[Store API: get, put, query, links_of, search, history] --> D[(items: one Loro document each)]
    S --> I[(local index: fields, links, text, derived)]
    S --> Y[sync: push, pull, merge]
    Y --> T1[transport: git ref]
    Y --> T2[transport: folder]
  end
  T1 -- "git push / fetch, a ref outside refs/heads/" --> O[(remote)]
```

What it gives an application:
- **No archive.** Finished items stay where they are. Lists come from the index, and a command loads only the items
  it needs, so 50,000 settled items cost what their index rows cost.
- **Two people editing one text both keep their edits:** text is Loro text, merged character by character.
- **Every item's history,** by whom and when, from its document.
- **Offline first:** every replica works on its own copy and syncs when it can.

What it costs:
- **Loro at its core** (MIT), whose binary encoding has no stated compatibility promise across 1.x (§4.3).
- **The data isn't readable with plain git tools:** sidedb reads it, and exports it as JSON (§4.4).

## 2. The data model

### 2.1 Item

| Part | What | In the Loro document as |
|---|---|---|
| `id` | a UUID v7: unique without coordination, ordered by creation | the document's identity (its file name in the transport) |
| `kind` | the application's name for what it is (atm: `task`, `review`, `claim`) | a field set once at creation, never changed |
| `fields` | key → value | a map, one entry per field |
| `links` | typed edges to other items: `(rel, target, attributes)` | a map of link ID → link, so two replicas adding links both keep theirs |
| history | who changed what, when | Loro's changes: peer, Lamport clock, dependencies, timestamp, message |

**Values,** by the field's type in the kind's schema (§2.3):
- **scalar:** a string, number, boolean, null, or a JSON object kept whole. Last writer wins (Loro's map).
- **text:** Loro text. Concurrent edits merge character by character (Fugue).
- **list:** a Loro list, for an ordered field both sides append to (atm: a task's notes).
- **counter:** a Loro counter, for something both sides increment.

An item is never deleted from history. Deleting is a `deleted` field (a tombstone) the index leaves out of lists, so a
deletion merges like any other change.

**One document per item** (settled, CR-422): small sync units, lazy loading, per-item history and trimming. Lists come
from the index, so the single import one document per kind would give isn't needed (the spike: 10,000 items load in
67 ms, and a list opens none).

### 2.2 IDs and keys

The item ID is sidedb's. A human key (atm's `ATM-12`) is the application's: a field, with its uniqueness the
application's rule, kept by its derived-data hook (§2.5) when a merge brings a clash.

### 2.3 Kinds and schemas

The application registers each kind:
- its fields, each with a type (§2.1) and whether it's indexed or searched;
- its link relations, and what a link may point to;
- its rules: validation before a write, and the derived-data hook (§2.5).

sidedb validates writes against the schema. An unknown field from a newer version is kept and carried through, never
dropped, so an older application doesn't erase a newer one's data.

### 2.4 The index

A local index per replica, never synced. It's rebuilt from the documents whenever it's missing or its version is
older. It holds:
- each item's kind, its indexed fields and its tombstone, for lists and filters (atm: `kind = task and status in
  (todo, in_progress) and sprint = S`);
- links both ways, so "what depends on this item" or "the comments of this review" is one lookup;
- full-text search over the searched fields;
- the derived data (§2.5);
- each document's version, so a sync updates only what changed.

**SQLite with FTS5** (settled, CR-422), through `rusqlite` with its bundled SQLite: one file, with queries. The spike
measured queries under a millisecond at 10,000 items, and full-text in 2 ms at 50,000.

### 2.5 Derived data

The application's hook runs after every local write and after every merge, for each item that changed and the items
linked to it. It writes into the index, never into the documents, because derived data is a function of the data and
must never conflict. There are three levels:

1. **An item's derived fields** (atm: a task's ready or blocked, from its dependencies' statuses through links; a
   review's open comments).
2. **Events,** one row each in the index's `events` table: `(time, item, kind, actor, what)`, the facts timelines and
   statistics are built from (atm: a task created, started, done; a review opened, decided). The hook emits them from
   what changed.
3. **Aggregates over many items,** kept up to date as events arrive, or queried from the events table with its
   indexes (by time, item, actor, kind) (atm: throughput, cycle times, burndown, the project and agent timelines).

**Events come from the data, not from Loro's history.** Loro's history is trimmed (§4.2), and an index is rebuilt
from the documents whenever it's missing. A timeline read from the change log would lose its past at the first trim,
and every replica would show a different past. So everything a timeline needs is kept in the items themselves (a
status's time and actor, a list of notes), and the hook turns that into events. A rebuilt index has the same events on
every replica.

Each aggregate is the application's, registered like a kind. sidedb gives the event table, the incremental hook, and
a query over time windows and buckets.

A merge's hook also gets the merge's **concurrent writes** (§3.3), so the application can turn them into whatever its
rules say: a value a rule picks, written as a normal change, or an entry for a person to resolve (atm's `conflicts`).

## 3. Sync

### 3.1 Push, pull, merge

A replica keeps every item's document locally (§4.1). Sync with a transport is:

1. **Pull:** ask the transport for its items' versions (version vectors), fetch the updates for every item whose
   remote version has changes this replica lacks, check each blob (§3.3's last point), and import them. Loro's import
   is idempotent and order-independent, so a repeated or reordered pull converges.
2. **Merge:** importing *is* the merge: no three-way base and no merge driver. sidedb then works out the concurrent
   writes (§3.3), runs the derived-data hook, and updates the index.
3. **Push:** send every item whose local version has changes the remote lacks.

**Made to run often, in the background.** A write never waits for a sync: it is local, and syncing is the
application's to schedule (atm: every minute by default, and soon after a write). So a sync with nothing new must be
cheap: the git transport asks the remote for its ref's commit first and stops there when it's the one last merged, and
pushes only when there are local changes. A sync that fails (offline, rejected) leaves the replica as it was, and the
next one picks up.

### 3.2 The git-ref transport

- **The ref:** one ref outside `refs/heads/` (atm: `refs/atm/data`), so CI and branch rules don't apply; the
  application names it, configurable for hosts that refuse custom refs.
- **The ref's tree:** one blob per item, each a Loro snapshot of that item, in fan-out folders:
  `items/<the ID's last two hex digits>/<id>.loro`. There is also `store.json`, holding the store's format version,
  its fan-out, the encoding's Loro version and the replicas' last known versions (§4.2).
  - **Why a fan-out:** a commit rewrites every tree on the path to each changed blob. A flat `items/` tree of 50,000
    entries is about 3 MB, rewritten on every change. With 256 folders, a change rewrites the root's 256 entries and
    one folder's roughly 200, a few KB.
  - **Why the last digits:** a UUID v7 begins with its timestamp, so its first digits would put each period's items
    in one folder. Its last 12 hex digits are random, so the last two spread items evenly without hashing, and anyone
    can tell an item's folder from its ID.
  - **Why two digits (256 folders), not three (4,096):** 256 keeps folders to a few hundred entries up to about
    100,000 items, and a commit's root tree small. A store expected to grow far past that sets three in `store.json`
    when it's created; changing it later rewrites the tree once.
  - **Alternatives:** one blob per kind (any change rewrites a large blob), or update blobs appended per change and
    compacted (smaller writes, more objects). Measure before choosing either over snapshots.
- **Pulling:**
  - `git fetch <remote> +<ref>:<ref's remote-tracking name>`.
  - git's tree diff between the last merged commit and the fetched one names the items that changed there, so only
    those blobs are read and imported.
- **Pushing:**
  - The changed items' snapshots are written as blobs, then the trees.
  - The commit's parents are the local data commit and, after a pull, the remote's.
  - The ref moves by compare-and-set under a lock in the clone, then `git push`, never forced. A rejection means pull
    and push again.
- **Who:** a commit's author is the person the application runs for, and its message is the application's, never
  item text.

A snapshot per item rewrites that item's whole blob on every change. git's deltas keep the pack small, and an item is
kilobytes. Storing updates as separate blobs and compacting them now and then is the alternative if measuring shows a
need.

### 3.3 Concurrent writes, found

Loro's map keeps one value when two replicas wrote the same key concurrently, and says nothing about it. It does expose
the history: each change's peer, Lamport clock and dependencies, and the version before and after an import. After a
pull, for each imported item:
- take the version this replica had (`before`) and the remote's (`theirs`);
- the changes in `theirs` but not in `before`, and those in `before` but not in `theirs`, are the two concurrent sides;
- a field written on both sides is a concurrent write: `(item, field, our value, their value, the kept value, who)`.

The spike proved it (its report, *What held*): `export_json_updates_without_peer_compression(&theirs, &before)` gives
one side's changes, swapping the two the other's, and each change's map ops name their container and key. A same-value
write on both sides is no write (Loro records none).

**The kept value is arbitrary:** Loro keeps the higher Lamport time, then the higher peer ID, and peers are random
(§3.4). So the hook (§2.5) gets every concurrent write, and the application's rules decide, never the kept value. Text
and lists have none of these: they merge.

**Every blob is checked before its import:** `LoroDoc::decode_import_blob_meta(bytes, true)` reads a blob's header and
checksum without a document, and refused every bad blob the spike gave it; an import that fails leaves the document as
it was.

### 3.4 Peers

A Loro peer ID is a random 64-bit number. Two writers sharing one corrupts a document. Each process that writes takes a
fresh random peer ID: never stored, never shared. Many short-lived peers make each document's version vector longer,
which history trimming (§4.2) shortens.

## 4. Storage and keeping it small

### 4.1 Local

Where a replica keeps its documents between commands. For a git repository, in the clone's common dir (shared by every
worktree), under the application's folder (atm: `.git/atm/items.sqlite`).

| | A. One file per item | B. A file per item plus an update log | C. In the index's SQLite file (chosen) | D. No local copy: git's objects only |
|---|---|---|---|---|
| What | `items/<fan-out>/<id>.loro`, a snapshot, replaced whole on each change | the snapshot, plus each change appended to `<id>.log`, folded in now and then | a table `items(id, kind, version, snapshot)` and a table of pending updates, beside the index's tables | each command reads the item's blob from the ref with `git cat-file` |
| A write | write a temp file, then rename it; one file sync per item | an append; cheap | one transaction: documents and index together, any number of items | blobs, trees, a commit: several git processes |
| A change to several items | several files: a crash can leave some written | the same | atomic | atomic (one commit) |
| The index and the documents agreeing | two places, made to agree after a crash | the same | always: one transaction | the index rebuilt from the ref |
| 50,000 items | 50,000 files: slow to list and scan on Windows (NTFS, antivirus on every small file) | 100,000 files | one file | git's pack |
| Readable from the shell | `sidedb export` either way | the same | the same, or `sqlite3` | `git cat-file`, still Loro |
| New dependency | none | none | none beyond the index's (SQLite, §2.4) | none |

**C:** documents, pending updates and the index live in one SQLite file. A command reads only the rows it needs, and
a write is one transaction that also updates the index, so the two can never disagree. Files per item (A, B) cost the
most on Windows. D makes every command pay for git processes, and applications like atm run many short commands.

- **With the git transport, the ref is the record:** the SQLite file is a cache of it plus the changes not yet
  committed to it. Each write commits to the local ref after its transaction, so the file can always be rebuilt from
  the ref. It isn't in the working tree, and is never committed.
- **Without git,** the SQLite file is the replica, and the folder transport is what replicas share.

### 4.2 No archive: history trimmed instead

- **Lists never read every item:** they read the index. A command loads the documents it touches. So the number of
  settled items no longer slows anything.
- **What still grows is history,** per item. Loro's shallow snapshot keeps an item's current state and its history
  after a version F, and drops what's before.
- **The catch:** a replica whose unsynced edits are anchored before F can never merge them afterwards. The spike
  showed it: such an edit is refused whole, and the document is unchanged.
- **So sidedb trims an item only:**
  - behind every replica's last known version: `store.json` records each replica's version at its last push;
  - and only when an item's history is large (by default over 1 MB), or on demand;
  - a replica not seen for a long time (90 days by default) is dropped from that record, which is said when it
    happens.

### 4.3 Encoding

Loro's docs state no promise that 1.x stays able to read what an earlier 1.x wrote. So:
- **Pinned:** `loro` at an exact version in `Cargo.lock`, upgraded on purpose, never by a Dependabot minor bump alone.
- **Fixtures:** documents written by each pinned version are kept as test fixtures. Every upgrade must read them, and
  CI checks it.
- **Recorded:** `store.json` records the Loro version that wrote the store. A sidedb that finds a newer one refuses to
  write, says to upgrade, and still reads.

### 4.4 Readable without Loro

`sidedb export --json` writes every item as JSON: its fields, links and history summary. It's the way out, the input
for debugging, and what an application's checks read against its schema.

## 5. Security

- **A new place data comes from:** the remote's ref, written by anyone with push rights, without a pull request anyone
  reviews. Item text is data, never commands; an application that hands it to agents says so.
- **A rewritten or deleted remote ref** is merged and pushed back (Loro's merge never loses a change it has seen).
- **Malformed input:** a corrupt or hostile document must fail to import with an error, never crash the application or
  grow without bound. Each blob is checked before its import (§3.3); sidedb caps a document's size and a pull's total;
  the import is fuzzed.
- **No item text in commit messages** or in the index's file names.
- **Its dependencies:** `loro` and `rusqlite` (bundled SQLite), through `cargo deny`.
- **CI:** the ref triggers nothing.

## 6. The crate in public

- **Its own repository,** `solo-swe/sidedb`, Apache-2.0, on crates.io. Applications depend on it by version.
- **No application in it:** kinds, rules and transports beyond git ref and folder are the application's. Its tests use
  their own kinds.
- **Its API, in one breath:** `Store::open(path, schema)`, `get`, `put` (a change: fields, links, a message),
  `query`, `links_of`, `search`, `history`, `sync(transport)`, `export`. Plus the `Transport` trait and the hooks.
- **Documented** for others: the model, the merge, the trimming rule and the encoding caveat (§4.3).

## 7. Implementation, in order

Step 1, the spike (ATM-1065), is done: its report says go. These tasks go into sidedb's own task list when A0 creates
the repository.

### 7.1 What the spike changed in the plan

| Finding (the report's section) | Where it lands |
|---|---|
| Concurrent writes are found from Loro's history as JSON, one call per side, only for items changed on both sides (*What held*) | S5 implements exactly that, the spike's check its first test |
| The kept value of a concurrent write is arbitrary: the higher Lamport time, then the higher peer ID (*What it settles* 1) | S6's hook gets every concurrent write; the application's rules decide |
| An edit from before a trim is refused whole, the document unchanged (*What it settles* 2) | S7 trims only behind every replica's recorded version, and reports a refused import as a replica too far behind |
| `decode_import_blob_meta` refuses a bad blob before any import (*What it settles* 3) | S5 runs it on everything a pull brings, then imports; S9 fuzzes both |
| The SQLite file is twice the snapshots: the text is in the snapshot and in FTS5 (*Measured*) | S4 decides between FTS5's own copy and an external-content table, measured |
| 10,000 items: writes in 226 ms, queries under a millisecond, a 40-item sync in 7 ms (*Measured*) | No change to §4.1's option C |
| The git transport, Windows and fuzzing weren't covered (*What it didn't cover*) | S10 measures the transport's costs; S1's CI runs on Windows; S9 fuzzes |
| The five checks (*The spike's code*) | sidedb's first tests (S2, S5, S7, S9), against its API |

### 7.2 The tasks (S1 to S11)

| | Task | What it is | Done when | After |
|---|---|---|---|---|
| S1 | **The skeleton** | on A0's repository: the workspace, README with the model (§2), CI on Linux, macOS and Windows, `cargo deny`, `loro` pinned at an exact version (§4.3) | an empty crate is green on all three | A0 |
| S2 | **Items and their documents** | the item (§2.1: a UUID v7, a kind set once, fields, links), the value types (scalar, text, list, counter), kinds and schemas with unknown fields carried through (§2.3), a fresh random peer per process (§3.4); `get` and `put` | the spike's *text merged* and *a deletion merged* pass on sidedb's API | S1 |
| S3 | **The local store** | §4.1's option C: one SQLite file with the documents' snapshots and pending updates; a write is one transaction, documents and index together; `Store::open(path, schema)` | a crash between a document and its index rows can't happen (a test kills a write midway) | S2 |
| S4 | **The index** | fields, links both ways and FTS5 search (§2.4), rebuilt from the documents when missing or older; `query`, `links_of`, `search`; the FTS5 copy decided by measuring (§7.1) | 10,000 items queried under a millisecond, as in the spike | S3 |
| S5 | **Sync and the folder transport** | the `Transport` trait; pull, merge and push by version vectors (§3.1); every blob checked before its import; concurrent writes found from both sides' history (§3.3); caps on a document's size and a pull's total (§5); the folder transport | the spike's *concurrent writes found* and *a corrupt blob refused* pass between two stores sharing a folder | S4 |
| S6 | **Derived data** | the hook after every write and merge, with the merge's concurrent writes (§2.5); the `events` table; a query over time windows and buckets | a test kind's derived field and events come out the same on two replicas and after an index rebuild | S5 |
| S7 | **History trimmed** | §4.2: each replica's last version recorded, a shallow snapshot only behind all of them, over 1 MB or on demand, a replica unseen for 90 days dropped and said so | the spike's *shallow snapshot, then sync* passes, and a too-old edit is reported, not lost silently | S5 |
| S8 | **The encoding policy** | §4.3: fixtures written by each pinned Loro version, read by every upgrade in CI; the writing version recorded; a newer one refuses to write and still reads | CI reads the fixtures; a store marked by a newer Loro is read-only | S2 |
| S9 | **Fuzzing the import** | `cargo fuzz` targets for a document's import and a pull's blobs (§5) | an hour's run on each target without a crash or an unbounded allocation | S5 |
| S10 | **The git-ref transport** | §3.2: the fan-out tree and `store.json`, pull by tree diff, push by compare-and-set under the clone's lock, retries, offline, a rewritten or deleted remote ref (§5); integration tests on real git; the costs the spike didn't measure (a commit for a sync of 1, 20 and 1,000 items, the tree diff) | two clones of one bare repository converge, offline edits included, on all three platforms; a sync with nothing new costs one remote query and writes nothing | S5 |
| S11 | **Export and the first release** | `export --json` (§4.4), `history`, the docs others need (§6: the model, the merge, trimming, the encoding caveat); version 0.1 on crates.io | published, with the user's approval | S6 to S10 |

```mermaid
flowchart LR
  A0["A0 (atm's ATM-1066)<br/>the repository, sidedb 0.0.0"] --> S1[S1 skeleton] --> S2[S2 items] --> S3[S3 local store] --> S4[S4 index] --> S5[S5 sync, folder]
  S2 --> S8[S8 encoding]
  S5 --> S6[S6 derived data]
  S5 --> S7[S7 trimming]
  S5 --> S9[S9 fuzzing]
  S5 --> S10[S10 git ref]
  S6 & S7 & S8 & S9 & S10 --> S11[S11 0.1 on crates.io]
```

## 8. Decisions

1. **The name:** sidedb (Hakan, CR-422). Free on crates.io and as `solo-swe/sidedb` on 2026-12-15. Two small personal
   GitHub repositories use the name (`Viesha/sidedb`, last changed 2022, and `Parkchansik/sideDb`, 2023).
2. **One document per item** (§2.1, CR-422).
3. **The index:** SQLite with FTS5 (§2.4, CR-422).

What sidedb's first ADR, in its own repository, records:
- sidedb's model (§2) and its sync (§3), with Loro as the merge.
- Concurrent writes found from Loro's history, and handed to the application's rules (§3.3).
- No archive: history trimmed behind every replica's version instead (§4.2).
- The encoding policy (§4.3).
