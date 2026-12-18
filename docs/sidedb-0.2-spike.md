# Spike: sidedb 0.2 carries atm's data (ATM-1125)

[0.1's spike](sidedb-0.1-spike.md) (ATM-1108) put sidedb 0.1.0 through what [atm on sidedb](git-ref-store-design.md)
needs, and filed seven issues in sidedb's inbox. sidedb 0.2.0 is now on crates.io (2026-12-18). Its API is rebuilt
around handles, and most of those issues are answered. This spike ports 0.1's sections to 0.2, adds sections for what
0.2 adds, and sets the numbers beside 0.1's.

**Result: go, with one cost to raise with sidedb.** Everything atm relies on still holds, and 0.2 fixes what 0.1's
spike found:
- the merge's rule for a status is a resolve rule in the schema, and the status comes out the same on both clones;
- a link to a big item no longer slows its writes (3.5 ms under a sprint of 2,000, against 132 ms in 0.1);
- a sprint's counts are **aggregates**: right, queryable and right across clones, for 0.3 ms more per write;
- events are counted by group, so one sprint's counts come from the index (3.1 ms);
- the first push of 10,000 takes 0.45 s, not 1.1 s, and pushes and pulls of a few changes are as fast or faster;
- on Windows the first push of 10,000 takes 1.2 s, not 57 s, Defender scanning or not, and a push of 100 changes 0.7 s,
  not 2 s;
- a database is read at a past revision, and reverted to one.

**The cost:** every call now costs about 3 ms in a database of 10,000 tasks, a read of one item included, against
about 0.4 ms at 100 tasks and 0.4 ms for 0.1's status change at 10,000. **Traced (section 18b, CR-447):** every call
first checks whether a sync is due. That check reconciles deletions, which reads and decodes every item's version
(`deletion::due` → `db::versions`: `SELECT id, version FROM items`), and scans the change log since the last push. The
first grows with the number of items: about 0.3 µs an item, 9.1 ms a call at 30,000. The second goes once the database
has pushed. A query also returns whole items, with no count and no IDs only, so counting 10,000 matches takes 200 ms
(0.1: 1.4 ms for 2,000 IDs). Neither stops atm at this project's size: a command makes a few calls. But it changes how
atm counts (*What it changes* 1), and the first is a regression to report to sidedb (*For sidedb* 1).

- **sidedb:** `sidedb` 0.2.0 from crates.io (`=0.2.0`), which pins `loro` 1.21.1 and `cel` 0.16.1 and bundles SQLite
  through `rusqlite` 0.44. Rust 1.99.0, the toolchain atm pins and 0.2's minimum.
- **Measured on Linux,** a developer machine, release build, two runs that agreed within 10%.
  - **Windows** (CR-447): the pushes, the pulls and the per-call probe, in the Windows 11 VM 0.1 ran in (Docker, on the
    same machine), with MinGit 2.56.1, Defender scanning and then with the folder excluded (*On Windows*, below).
  - **macOS:** not run, as before.
- **The code:** about 1,900 lines in [`spikes/sidedb-0.2/`](../spikes/sidedb-0.2/), a workspace of its own that CI
  never builds. `cargo run --release --manifest-path spikes/sidedb-0.2/Cargo.toml -- <an empty folder>` runs it all
  again, and [its README](../spikes/sidedb-0.2/README.md) lists the sections that run alone. API details come from
  sidedb's public docs (docs.rs and its repository's guides), and the compiler.

## What it tried

The same program as 0.1's, ported, with three new sections:
- **16. Aggregates:** the sprint's counts as aggregates;
- **17. Database revisions:** a database read at a past revision and reverted to it;
- **18. What a write costs:** writes and reads by database size, sync mode, and on disk or in memory.

```mermaid
flowchart LR
  subgraph clone_a["clone a (Ada)"]
    RA["GitRepository::open(a)"] --> DA["database('atm')<br/>items(), schema(), events()"]
  end
  subgraph clone_b["clone b (Bo)"]
    RB["GitRepository::open(b)"] --> DB["database('atm')"]
  end
  DA -- "sync: one git fast-import" --> R[("remote.git<br/>refs/sidedb/db/atm")]
  DB -- "sync" --> R
  P["another process<br/>(the spike run again)"] -- "items().create" --> DA
  DA -- "changes(since cursor).follow()" --> W["the change feed"]
```

**What 0.2 changed in the code:**
- **Opening:** `Store::open_in_repository(path, name, schema)` is now `GitRepository::open(&RepositoryOptions)`, then
  `database("atm")`, or `create("atm", schema)` for a new one. A database is a handle. Its `items()`, `schema()` and
  `events()` borrow it.
- **The schema** ([`src/model.rs`](../spikes/sidedb-0.2/src/model.rs)) is the same kinds, built with
  `SchemaChange::first()`. "Ready" is the same CEL, now `KindSchema::derived`.
- **atm's rule for a status set apart** is no longer a `Hook`. It is a resolve rule on `status`: CEL over `values`,
  the two values set apart, that picks the later one in atm's order:
  ```text
  'done' in values ? 'done' : ('skipped' in values ? 'skipped' : ('in_review' in values ? 'in_review' :
  ('blocked' in values ? 'blocked' : ('in_progress' in values ? 'in_progress' : ('todo' in values ? 'todo' : null)))))
  ```
- **Bulk writes:** 0.1's `put_all` is now `Items::import`, which reads changes as JSON lines in one transaction.
  `Change` isn't `Serialize`, so the spike keeps its own copy of each change (`Draft`). It writes that copy either as
  a `Change` or as an import line.
- **Sync:**
  - `GitTransport` and `sync_through` are gone: a database syncs itself (`sync`, or `SyncOptions::if_due`).
  - The schedule is the replica's `Settings`, set with `Database::update`.
  - Reading the changes with `follow` syncs when one is due.
- **Reading:**
  - A query yields whole `Item`s, not IDs.
  - The feed is an iterator of `Update`s, each with its cursor.
  - History is revisions, not commits.

## What held

| § | What | What it did | Held |
|---|---|---|---|
| 1 | **atm's kinds** | As in 0.1: ready is `[ATM-1]`, then `[ATM-2]` once ATM-1 is done; search finds the description; notes are a list. The sprint's derived `tasks`, `done` and `open` are right (2, 1, 1). | yes |
| 2 | **Sync through git** | a pushes its 7 items in 22 ms. b opens `atm` by name before it has pulled anything (6 ms); its first sync pulls the 7. The remote has `refs/sidedb/db/atm` beside `main`, nothing in any branch. | yes |
| 3 | **Writes made apart** | a sets ATM-2 in progress, b sets it done: **the resolve rule makes it `done` on both, and it isn't reported**, as a rule settled it. Both edits to the description are kept. `name` set apart, with no rule, is the one concurrent write reported, with `ours`, `theirs` and `kept`, the same value on both clones. The clashing keys are two tasks, renumbered by atm as in 0.1. | yes |
| 4 | **The change feed** | Another process writes a task; `changes(since cursor).follow()` yields it 97 to 98 ms after that write returned (0.1: 92 to 94). | yes |
| 5 | **History and revert** | ATM-1's 9 revisions, each with its author, its peer and counter, and the fields it changed, Bo's among Ada's. `Items::revert` to its first revision restores the whole item (name, status, description and notes), as 0.1's `revert_item` did, and adds a revision. | yes; one change's undo is still atm's to build (*What it changes* 5) |
| 8 | **A newer atm on one machine** | a adds `due` with a lens (`SchemaChange::new(lens).parent(v1)`), writes it, pushes. b, before it syncs, is refused (`kind task has no field due`). **After its sync, b has schema 2, as the schema syncs with the data: it reads and writes `due`.** a sees b's rename and b's `due`, and queries it. | yes, and better: see *What it changes* 4 |
| 9 | **Sync on a schedule** | Both replicas set to sync every 5 s and 1 s after a write (`Settings`), then only `sync` *if due*: b has a's write 5.3 s later. b following its changes, with no sync call of its own, sees a's next write 5.2 to 5.4 s after it. | yes |
| 6 | **10,000 tasks** | Below. | yes |
| 7 | **In an async server** | One database behind a mutex, 200 requests through `spawn_blocking` (50 writes, 150 queries), and a watch thread following the changes on a database of its own: it saw all 50 writes. 323 to 362 ms, against 0.1's 20 ms. Each query counts the 2,000 or more tasks to do by loading them (below). | yes; slower |
| 10 | **Sprint and project stats** | 10,000 tasks in five sprints of 2,000. A sprint's counts derived over its neighbors: right, but a write to one of its tasks takes 84 ms (0.1: 175 ms). Counts by queries: a sprint's, 59 to 61 ms; the project's, 223 ms (0.1: 1.6 and 3.8 ms): a query now loads every match. | derived on the sprint, still too slow; by queries, now slow |
| 16 | **Aggregates** *(new)* | The same, with the sprint's `tasks`, `done`, `open`, `in_progress` and `blocked` as aggregates (`Aggregate::count("task", "in").when(…)`): right (2000, 1200, 800), moved by a task's change, read with the sprint, and a query finds the sprints with `open = 0`. A status change 3.9 to 4.1 ms, a rename 3.9 ms (3.5 ms with no counts). Two clones setting one task's status apart, another task blocked, a new sprint: the same counts on both after a sync. | yes |
| 11 | **20 watchers** | 20 processes, each following the changes on one database, idle 8 s, then one write: ready in 0.09 s, each saw the write in 3 to 99 ms (median 67 to 69), and all 20 used 2 to 4 ticks of 10 ms of CPU in all. | yes |
| 12 | **Several agents on one task** | Apart, on two clones: both notes and both description edits kept; the status settled by the rule (in review over in progress) and not reported; `name` reported. At once, in one clone: four processes, 50 writes each, all 200 notes and 200 letters there, none refused, 0.52 s (0.1: 0.32 s). | yes |
| 13 | **Counts kept as writes go** | As in 0.1: on one clone the eager counters, the marker and sweep, and the local view built from the feed all stay right. On two clones changing one task apart, the counters drift by 2, and a repair from queries fixes them. The local view stays right. The case 0.1 couldn't explain (a change pulled before its sweep, swept on both) comes out right again, still not traced. | counters drift, as `Counter`'s docs now say (SDB-IN-7); the local view, yes |
| 14 | **A link to a big item** | 10,000 tasks in sprints that derive nothing. A status change 3.5 ms linked to a sprint of 2,000, 3.6 ms to one of 200, 3.1 ms with the sprint as a field and no link (0.1: 132 ms, 13 ms, 0.14 ms). Linked to a sprint that derives its counts over its neighbors: 84 ms. To one that keeps them as aggregates: 3.9 ms. | **yes: SDB-IN-4 fixed it** |
| 15 | **Counts derived as events** | Each task derives an event per status, its `group` the sprint. The project's counts: 13.5 to 14.9 ms. All 20 sprint and status counts, by group: 13.5 to 14 ms. One sprint's done, by group: 3.1 to 3.3 ms. A status change: 3.1 to 3.3 ms. Right across two clones. Probes: an expression reading an unknown name, or `has(previous)`, is refused when the schema is made; `has(item.derived)` is taken and reads as false. | yes |
| 17 | **Database revisions** *(new)* | After two syncs, `Database::log` lists both, each with its time, message and items. `Database::at(revision)` reads the database as it was at the first: ATM-1's old name and status, no ATM-2. Writing to it is refused (read-only). `Database::revert` to it changes ATM-1 back and deletes ATM-2. | yes |
| 18 | **What a write costs** *(new)* | Below. | the cost to raise with sidedb |

## Measured

| | 0.1 | 0.2 |
|---|---|---|
| Sync of 7 items: a's push | 25 ms | 22 ms |
| 10,000 tasks in one transaction (`put_all`; `import`) | 1.0 to 1.1 s | 1.25 to 1.38 s |
| 1,000 links, one write each | 0.37 s | 4.5 to 4.6 s |
| Open the database again | 8 to 10 ms | 6.4 to 6.7 ms |
| Query `status = todo` (2,000) | 1.4 ms (IDs) | 56 to 60 ms (items) |
| Query `ready` (1,001) | 0.4 ms | 26 to 27 ms |
| Load those 2,000 tasks | 42 to 46 ms | 59 ms (the query itself) |
| Full-text search | 0.4 ms | 4.0 ms |
| One status change | 0.4 ms | 3.5 to 4.0 ms |
| **First push of the 10,000** | 1.1 to 1.2 s | **0.45 to 0.47 s** |
| A push of one change after it | 0.07 s | 0.052 s |
| A push of 100 changes | 0.12 s | 0.082 s |
| A sync with nothing new | 0.04 s | 0.032 s |
| A new clone's first pull of the 10,000 | 1.7 s | 1.77 s (open: 6 ms) |
| A pull of one change | 0.05 s | 0.047 to 0.049 s |
| 20 watchers: ready; seeing one write | 0.14 s; median 47 ms | 0.09 s; median 67 to 69 ms |
| The remote after `git gc`; the local store | 3.1 MB; 26 MB | 3.2 MB; 26 MB |
| 200 requests in the server (§7) | 20 ms | 323 to 362 ms |
| A status change under a sprint of 2,000 deriving its counts | 175 ms | 84 ms |
| The same, the sprint deriving nothing | 132 ms | 3.5 ms |
| The same, the counts as aggregates | | 3.9 to 4.1 ms |
| A sprint's counts: queries; events | 1.6 ms; 4 ms | 59 to 61 ms; 3.1 ms by group |

**The largest jumps** (CR-447), each from one of the two causes below:
- **1,000 links, one write each** (0.37 s → 4.5 s): no aggregates there; section 6's tasks derive only `ready`. Each
  write is one call at 10,000 tasks, so it pays the per-call cost (about 2.7 to 3.1 ms, section 18b) plus deriving
  `ready` on the task linked to (about 1 ms more than a status change). 1,000 × 4.5 ms.
- **Query `status = todo`** (1.4 ms → 56 to 60 ms): 0.1's query returned 2,000 IDs; 0.2's returns the 2,000 items,
  loaded. Loading them took 42 to 46 ms in 0.1 too, so most of the jump is the load a query now always does, plus one
  call's cost. The same holds for `ready` (0.4 → 26 ms, 1,001 items).
- **A sprint's counts by queries** (1.6 ms → 59 to 61 ms): the same cause, four queries each loading the sprint's
  matching tasks. Aggregates (read with the sprint, 0.3 ms more per write) and events by group (3.1 ms) give the same
  counts without loading anything, which is why *What it changes* 1 counts that way.

**Section 18, what one call costs**, in a database of that many tasks:

| | 100 | 1,000 | 10,000 | 10,000 in memory |
|---|---|---|---|---|
| A status change, sync scheduled | 0.64 to 0.75 ms | 0.78 ms | 3.5 to 3.6 ms | 2.7 to 2.8 ms |
| The same, sync manual | 0.66 to 0.87 ms | 0.86 ms | 3.6 to 3.7 ms | |
| A read of one item | 0.35 to 0.50 ms | 0.53 ms | 3.1 to 3.2 ms | 2.3 ms |
| A query matching one task | 0.40 to 0.48 ms | 0.58 ms | 3.1 to 3.2 ms | |
| A query matching all of them | 4.4 to 5.5 ms | 22 ms | 194 to 200 ms | 175 to 179 ms |
| The same with `limit(10)` | 0.78 to 1.2 ms | 1.0 ms | 4.0 to 4.3 ms | |

- **Git got faster.** The first push is 2.4 times faster, and small pushes and syncs are 25 to 30% faster. That is
  SDB-IN-1 (one `fast-import`) and part of SDB-IN-2. On Windows, where git was the whole cost, they count for much
  more: the first push is 47 times faster there (*On Windows*, below).
- **Everything in the store got slower, by a cost per call.** Each call costs about 3 ms at 10,000 tasks, against
  0.4 ms at 100. The cost:
  - **is the same for a read and a write,** and for a query matching one task;
  - **is not the sync:** a manual sync mode costs the same;
  - **is not the disk:** in memory a read takes 2.3 ms;
  - **is per call:** `limit(10)` costs one call plus 10 items.

  So something is done over the whole database on every call. Profiling needs a kernel setting this machine doesn't
  allow, so it was traced from sidedb's source at `v0.2.0` on GitHub, then measured (section 18b):
  - **Every `Items` call checks whether a sync is due** (`LoroSqliteDatabase::store` → `sync_due` →
    `Store::sync_due_through`), a read too. 0.2's changelog says so: "every method syncs first when one is due". 0.1's
    reads and writes didn't.
  - **That check first reconciles deletions,** before it looks at the sync mode. With no deletion in force,
    `deletion::due` still reads every item's version and decodes it (`db::versions`), to see whether a deleted item is
    set aside. That is the part that grows with the database:

    | A read of one item, pushed, sync manual | 1,000 tasks | 10,000 | 30,000 |
    |---|---|---|---|
    | | 0.43 ms | 2.7 ms | 9.1 ms |

  - **Then it reads when the oldest unpushed write was made** (`db::schedule`), a scan of the change log since the last
    push, with no index on its `source`. It goes once the database has pushed: at 10,000 tasks a read took 3.1 ms never
    pushed, 2.7 ms just after a push; at 30,000, 15.8 ms and 9.1 ms.

  0.1's status change took 0.4 ms at 10,000. This is the regression to raise (*For sidedb* 1).
- **Queries return items, so counting is loading.** There is no count and no IDs-only query: counting 10,000 matches
  takes 200 ms. 0.1's 1.4 ms for 2,000 returned IDs. Counts come from aggregates or events instead (*What it changes*
  1). A count is worth asking for anyway (*For sidedb* 2).
- **A due sync runs inside the call that finds it due.** In section 6, the 10,000 tasks were already pushed when the
  spike's own first push ran (it pushed 1 item): a call made after the schedule's 5 s had pushed them. A new clone's
  first query, in the first push run, took 2.3 s and found the 9,900 tasks: the read pulled them. So with the default
  schedule, any command can wait for a sync. sidedb said as much for 0.1 (*no background threads*); in 0.2 it is any
  call, reads included.
- **On Windows** (CR-447): the push section and the probe, run in the Windows VM 0.1 used, against 0.1's run there.
  Defender made no difference to 0.2 (within 10% either way), so the table gives the run with it scanning:

  | 10,000 tasks, on Windows | 0.1 | 0.2 |
  |---|---|---|
  | **First push** | **57 s** (27.5 s with the folder excluded) | **1.2 s** (1.3 s excluded) |
  | The same, 1,000 tasks | 7.8 s (4.6 s excluded) | 0.67 s |
  | A push of one change after it | 2.8 s, then 0.84 s | 0.70 s, then 0.68 s |
  | A push of 100 changes | 2.0 s (1.4 s excluded) | 0.73 s (0.70 s excluded) |
  | A sync with nothing new | 0.35 s | 0.33 s |
  | A new clone's first pull | 7.5 s | 7.2 to 7.9 s (open: 0.23 s) |
  | A pull of one change | | 0.48 s |
  | A read of one item, pushed, sync manual | | 8.7 ms (1,000: 0.74 ms; 30,000: 27 ms) |
  | A query matching all 9,900 | | 0.36 s |

  - **The first push is fixed,** the number SDB-IN-1 was filed for: one `fast-import` rather than 10,000 loose
    objects, so Defender, which scanned each of them, has nothing left to slow.
  - **What is left is git's start-up:** a push of anything costs 0.6 to 0.7 s and a sync with nothing new 0.3 s,
    against 0.05 s and 0.03 s on Linux. Starting a git process on Windows is the cost, so the rest of SDB-IN-2 (fewer
    processes per sync) is where Windows gains next.
  - **The first pull is unchanged,** at 7.5 s, against 1.8 s on Linux. A new clone does it once.
  - **The per-call cost is three times Linux's:** 8.7 ms at 10,000 tasks, 27 ms at 30,000. *For sidedb* 1's fix matters
    more here.
- **For atm, bearable today.** This project has about 1,100 tasks: about 0.8 ms a call on this machine (section 18's
  1,000), and a command makes a handful. The dashboard's views read many tasks, but in one query each.

## What it changes in the design

Against [the design](git-ref-store-design.md) as it stands after round 5 (CR-441):

1. **Counts are aggregates on the sprint, and the task links to it again** (§2.1 *Stats*, and 0.1's *What it changes*
   6). The design names a task's sprint in an indexed field, with no `in` link, for two reasons from 0.1: a link made
   every write slow (132 ms), and counts came cheaply from queries (1.6 ms). In 0.2 neither holds:
   - **the link costs nothing** (3.5 ms against 3.1 ms with no link, section 14);
   - **a query loads every match** (59 ms for a sprint's four counts, section 10).

   Aggregates do what 0.1 asked for in SDB-IN-5. A sprint's counts by status are kept as each linking task changes,
   for 0.3 ms more per write. They are read with the sprint, queryable (`open = 0`), and right across clones
   (section 16). So the task links to its sprint (`in`), and the sprint keeps its counts as aggregates. The indexed
   `sprint` field can stay for filtering, or the link can serve for it. The events stay for counts over time (a
   burndown, the stats view's per-day counts): `Events::count` by group gives every sprint's in 14 ms (section 15).
   Never derive a count over the neighbors (84 ms a write, section 10).
2. **The resolve rule is the schema's, as round 5 planned** (§2.3). It works as sidedb promised:
   - the rule's choice is written on both clones, and a clash it settles isn't reported (sections 3 and 12);
   - a field with no rule is reported once, with `ours`, `theirs` and `kept` (`ConcurrentWrite`, now with each
     side's revision), and the kept value is the same on every clone.

   The spike's rule is over status ids. The design's is over kinds (`{id, kind}`), and §2.3 stands as written.
3. **Sync settings are the replica's, and a due sync runs in any call** (§2.2 *Sync, often and in the background*).
   - `git config sidedb.atm.sync` and `.author` are no longer read. The schedule and the author mode are `Settings`,
     kept per replica, never synced (`Database::update`).
   - `sync_through` and `sync_if_due` are gone. `sync(&SyncOptions::new().if_due())` is the command's push. Reading
     the changes with `follow` syncs when due, so the service's watch is the background sync with nothing more
     (section 9: b following saw a's write in 5.2 s, with no sync call).
   - **A due sync runs inside whatever call finds it due, a read included.** So a command run while the service is
     up can still be held by a sync (0.05 s for a push, 1.8 s for a first pull of 10,000). Settings are per replica,
     not per process, so atm can't say "the service syncs, commands don't" by itself. Either a command's open asks for
     no sync (*For sidedb* 3), or atm accepts it: a push is 0.05 s on Linux.
   - The A4 task (ATM-1082) shrinks again: no transport, no policy object.
4. **The schema syncs with the data** (§2.1 *The schema*, the spike's §8). After a sync, a clone on an older atm holds
   the newer schema, and sidedb takes its writes to the new fields. The older atm doesn't know the fields, so it
   writes none of them. The design's "refused only when it tries to write one" becomes "refused until it syncs". What
   an older atm can't do is understand a new field, which is atm's to say (an upgrade notice when the database's
   schema is newer than atm's).
5. **Undo of one change is atm's to build** (§2.1 *Undo*, §6 question 9; A13). sidedb declined SDB-IN-3: there is no
   `Store::undo`, and 0.2 has no read of an item at one of its revisions. What 0.2 gives:
   - a revision's changed field names (`ItemRevision::changed`);
   - `Items::revert` of whole items to a revision;
   - `Database::at` and `Database::revert` at a sync's revision.

   So an undo that keeps later changes can be built at a push's granularity: read the item `at` the revision before,
   and write back only the fields the change named. It can't be built at one change's granularity. A13 stops waiting
   for sidedb, and its design says which granularity it offers. `Database::revert` replaces `revert_to` for restoring
   a whole project (section 17).
6. **atm writes changes as JSON lines for a bulk write** (§5, A8's conversion, and any command writing many items).
   `Items::import` is the one many-change transaction (10,000 in 1.3 s). `Change` isn't serializable, so atm builds
   the lines itself, as the spike's `Draft` does. It is a few lines, but the format is only described in
   `Change::from_json`'s docs.
7. **Opening is two steps, and a database is a handle** (§2.2 *The store*). `GitRepository::open` with the
   clone and the author (`RepositoryOptions::author`, or `Database::with_author`), then `database("atm")`, or
   `create` the first time. A clone opens the database by name before it has pulled it, and its first sync pulls it.
   The handle can move between threads but not be shared (`Send`, not `Sync`), as before: one per project behind a
   mutex in atm-api.

What it confirms, beyond those seven:
- **"Ready" is still sidedb's,** queried from the index (26 ms for 1,001 at 10,000, the items loaded).
- **The change feed** still replaces the file watchers and polling: under 100 ms from another process's write, and
  20 idle watchers cost almost nothing.
- **Several agents on one task** still lose nothing, in one clone or across clones.
- **The remote and the store** keep 0.1's sizes (3.2 MB after `gc`, 26 MB locally for 10,000 tasks).

## What it didn't cover

- **macOS:** not run, as before.
- **Trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing,** and many replicas with long histories.
- **Store format upgrades:** 0.2 upgrades older stores on first open. Each run here started from empty folders.

## For sidedb

Proposals, filed in sidedb's inbox only on the user's word: 1 is **SDB-IN-9** and 2 is **SDB-IN-8** (CR-447); the others are not filed.

1. **A call's cost shouldn't grow with the database** (filed: SDB-IN-9). Every call costs about 3 ms at 10,000 items, 9 ms at 30,000 and
   0.4 ms at 100, a read of one item too, in memory too, and whatever the sync mode (sections 18 and 18b). 0.1's write
   took 0.4 ms at 10,000. The cause, from 0.2.0's source and measured: the sync-due check every call makes reconciles
   deletions first, and `deletion::due` reads and decodes every item's version even with no deletion in force; then
   `db::schedule` scans the change log since the last push. Proposed: decide deletions from the deletion record alone
   (or only when it or the head changed), check the sync mode before either, and index the log's `source`.
2. **A query that counts, or returns IDs** (filed: SDB-IN-8). Counting 10,000 matches loads them all (200 ms). Aggregates and events
   cover a sprint's and a project's counts, but a filter's count (the dashboard's "12 tasks match") still loads every
   match. Either `Items::count(&Query)`, or a list of IDs.
3. **A handle that doesn't sync.** In the scheduled mode any call can run a due sync, a read included (section 6, and
   the first push run's 2.3 s query). An application with a process that syncs (atm's service) wants its other
   processes' calls never to wait for the network. Settings are per replica, so that can't be said per process today:
   an option when opening, or on `SyncOptions`, that a handle never syncs on its own.
4. **`Change` as JSON:** `Serialize` on `Change`, or a documented line format for `Items::import`, beside
   `Change::from_json`'s docs.

The issues 0.1's spike filed, as 0.2 answers them:

| Issue | In 0.2 | Seen here |
|---|---|---|
| SDB-IN-1, a push writes one pack | done: one `git fast-import` | first push 0.45 s, from 1.1 s, on Linux; 1.2 s, from 57 s, on Windows |
| SDB-IN-2, small pushes start fewer git processes | partly: a cheaper small sync, git config read once, one `cat-file --batch` | a push of one 0.052 s, from 0.07 s, on Linux; 0.68 s, from 0.84 s, on Windows, where git's start-up is still most of it |
| SDB-IN-3, undo of one change | declined | *What it changes* 5 |
| SDB-IN-4, derive a neighbor again only when needed | done | section 14: 3.5 ms, from 132 ms |
| SDB-IN-5, aggregates | done | section 16 |
| SDB-IN-6, events by their `what` | as groups | section 15: a sprint's counts 3.1 ms, by group |
| SDB-IN-7, `Counter`'s docs | done | section 13 |
