# Spike: sidedb 0.1 carries atm's data (ATM-1108)

[ATM-1065's spike](item-store-spike.md) put Loro through what sidedb's design needed. sidedb 0.1.0 is now on
crates.io, and it does more than [atm on sidedb](git-ref-store-design.md) assumed. This spike puts the released crate
through what atm needs from it, on Linux and on Windows, before the design's next round and ADR-017 (ATM-1076).

**Result: go.** Everything atm relies on held, on both systems:
- atm's kinds fit a sidedb schema;
- "ready" is computed by sidedb and can be queried;
- two clones' writes merge, with atm's rule deciding a conflicting status;
- another process's write reaches a watcher in under 100 ms;
- a clone on an older schema keeps working beside a newer one;
- 10,000 tasks are queried in about a millisecond;
- *(round 2)* a sprint's and the project's counts come from queries in a few milliseconds;
- *(round 2)* 20 watching processes on one database cost almost nothing;
- *(round 2)* four agents writing one task at once, and two clones writing it apart, lose nothing.

It also changes six things in the design (*What it changes*, below), and finds one cost to fix in sidedb: on Windows,
a first push of 10,000 items takes a minute, because each item becomes a loose git object. Written as one pack, the
same objects take 0.17 s instead of 29 s. It is filed in sidedb's inbox, with the cost of small pushes (SDB-IN-1,
SDB-IN-2).

- **sidedb:** `sidedb` 0.1.0 from crates.io (`=0.1.0`), which pins `loro` 1.21.1 and bundles SQLite through
  `rusqlite` 0.44. Rust 1.99.0, the same toolchain atm pins.
- **Measured:**
  - **Linux:** a developer machine, release build, two runs that agreed within 10%.
  - **Windows:** the Windows 11 VM (8 cores, Defender's real-time protection on), the same code cross-compiled with
    cargo-xwin, and git from git-for-windows' MinGit 2.56.1, unzipped for the run and checked against its published
    SHA-256.
  - **macOS:** not run here, as no Mac is at hand. sidedb's own CI runs its tests on `macos-15`, `ubuntu-24.04` and
    `windows-2025`.
- **The code:** about 1,100 lines in [`spikes/sidedb-0.1/`](../spikes/sidedb-0.1/), a workspace of its own that CI
  never builds. `cargo run --release --manifest-path spikes/sidedb-0.1/Cargo.toml -- <an empty folder>` runs it
  again; `-- push <folder> <items>`, `stats <folder>`, `feeds <folder> <watchers>`, `agents <folder>`,
  `incremental <folder>`, `links <folder>` and `events <folder>` run one measurement alone. Round 3's sections ran on
  Linux only.

## What it tried

One program, fifteen sections (10 to 12 added in the review's round 2, 13 to 15 in round 3). Each makes what it needs:
- a bare remote and two clones of it;
- for the server section, a store shared by threads.

```mermaid
flowchart LR
  subgraph clone_a["clone a (Ada)"]
    SA["Store<br/>open_in_repository(a, 'atm', schema)"]
  end
  subgraph clone_b["clone b (Bo)"]
    SB["Store<br/>open_in_repository(b, 'atm', schema)"]
  end
  SA -- "GitTransport::for_database<br/>push, fetch" --> R[("remote.git<br/>refs/sidedb/db/atm")]
  SB -- "push, fetch" --> R
  P["another process<br/>(the spike run again)"] -- "put" --> SA
  SA -- "changes(after cursor)" --> W["the change feed"]
```

**The schema** ([`src/model.rs`](../spikes/sidedb-0.1/src/model.rs)) is [§2.1's kinds](git-ref-store-design.md#21-the-kinds):
- task, sprint, inbox item, review, round and comment;
- the fields atm filters on are indexed, and its texts are searched;
- the links of §2.1 (`depends_on`, `in`, `from`, `about`, `of`, `on`, `reply_to`);
- a task's description and a comment's body are Loro text, and a task's notes a list.

"Ready" is a derived field written in CEL, sidedb's expression language:

```text
has(item.fields.status) && item.fields.status == 'todo' &&
!neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted &&
  !(has(n.item.fields.status) && n.item.fields.status == 'done'))
```

**atm's rule for a status set apart** is a `Hook`. Its `resolve` gets each concurrent write after a merge and returns
the changes that settle it: the later status in atm's order wins (to do, in progress, blocked, in review, skipped,
done).

*(After the spike, CR-441)* sidedb drops `Hook`: a resolve rule in the schema takes its place, a CEL expression over the
concurrent values whose choice the sync writes. The design's §2.3 has what that changes for atm; the spike ran on 0.1.0's
`Hook`, and is kept as it ran.

## What held

| § | What | What it did | Held |
|---|---|---|---|
| 1 | **atm's kinds** | Two tasks, one depending on the other; a sprint; a review, its round, a comment and a reply; two notes on a task. Ready is `[ATM-1]`; once ATM-1 is done, `[ATM-2]`: ATM-2 is derived again as ATM-1's neighbor, with no code of atm's. Search finds the description's words. | yes |
| 2 | **Sync through git** | a pushes its 7 items, b pulls them. The remote gets `refs/sidedb/db/atm` beside `refs/heads/main`, and nothing in any branch. | yes |
| 3 | **Writes made apart** | a sets ATM-2 in progress while b sets it done; a prefixes ATM-1's description while b appends to it; both create a task keyed ATM-3. b's merge reports the one concurrent write, `status`, with both values and the one Loro kept: `in_progress` in one run, `done` in the other. The hook makes it `done` on both clones. Both edits to the description are kept: `"Ada's start. The middle. Bo's end."`. The clashing keys are two tasks, not a concurrent write: atm finds them with a query and renumbers one. | yes |
| 4 | **The change feed** | A cursor taken, then another process writes a task to the same clone: `changes(after cursor)` returns it 92 to 94 ms after that process's write returned, on Linux and Windows alike (sidedb checks for other processes' writes every 100 ms). | yes |
| 5 | **History and undo** | ATM-1's 7 commits, each with its author (from the clone's git config), its time and the fields it changed, Bo's edit among Ada's. `revert_item` to its first commit restores the whole item as it was then. | yes, see *What it changes* 3 |
| 8 | **A newer atm on one machine** | a opens with a second schema version that adds `due` by a lens, sets it and pushes. b, still on the first schema, syncs, reads `due`, renames the task, and pushes. Setting `due` on b is refused (`kind task has no field due`). Back on a, the task has b's name and a's `due`, and a query on `due` finds it. | yes |
| 9 | **Sync on a schedule** | `sync_through` with a 5-second interval on both clones, then only `sync_if_due` calls: a's write is pushed by the call right after it, and b has it 3.9 to 5.5 s later. | yes |
| 6 | **10,000 tasks** | Below. | yes |
| 7 | **In an async server** | One store behind a mutex, 200 requests (50 writes, 150 queries) through tokio's `spawn_blocking`, and a watch on a thread of its own with its own store: the watch saw all 50 new tasks. | yes |
| 10 | **Sprint and project stats** | 10,000 tasks in five sprints of 2,000. A sprint's `tasks`, `done` and `open` derived in CEL from the tasks linking to it: right (2000, 1200, 800), moved by a task's change, and a query finds the sprints with `open = 0`. But every write to a task of that sprint then takes 175 ms (340 ms on Windows), not 0.4 ms: the sprint is derived again over its 2,000 neighbors. The same counts by queries on the task's indexed `sprint` and `status`: 1.6 ms for a sprint, 3.8 ms for the project, nothing added to a write. | counts by queries, yes; derived on the sprint, too slow |
| 11 | **20 watchers** | 20 processes, each with its own store and a `changes` wait on one database (an agent's review watch each), idle for 8 s, then one write. | yes, below |
| 13 | **Counts kept as writes go** *(round 3)* | Sprints with a `Counter` per status, on 10,000 tasks. **Eager:** a status change moves the sprint's counters in the same transaction. **Marker and sweep:** a write marks the task, and a sweep counts the marked tasks again. **A local view:** counts built once and moved by the change feed, never synced. Reading a sprint's counters: 0.08 ms (queries: 1.5 ms). On one clone all three stay right (the sweep: 100 in 0.93 s). On two clones changing one task apart, the eager counters and the sweep drift by 2: both machines count the same change, and their increments add up. A repair from queries fixes it, from one clone at a time. The local view stays right, as it reads the merged tasks. One case came out right where a double count was expected (a change pulled before its sweep, swept on both): not explained yet. | counters drift; the local view, yes |
| 14 | **A link to a big item** *(round 3)* | 10,000 tasks in 5 sprints, the sprints deriving nothing. A status change: 132 ms when the task links to a sprint of 2,000, 13 ms for a sprint of 200, 0.14 ms with the sprint as an indexed field and no link. | no: a sidedb cost |
| 15 | **Counts derived as events** *(round 3)* | Each task derives an event for its status (`KindSchema::event`, its `what` the sprint), again only when it changes. The project's counts from `event_counts`: 0.84 ms. A sprint's: 4 ms, reading the events and grouping them, as an event query can't filter on `what`. A status change: 0.14 ms. The same task changed on two clones apart: right on both. Probes: an expression reads only the item and its neighbors, not its earlier derived value. | yes |
| 12 | **Several agents on one task** | Apart, on two clones: each adds a note, renames, edits the description and sets a status. Both notes and both edits kept, the same on both clones; `name` and `status` reported as concurrent writes, the status settled by atm's rule, the name the same on both (Loro's pick, which atm could report as a conflict instead). At once, in one clone: four processes write the task 50 times each (a note, a letter in the description, a status): all 200 notes and 200 letters there, no write refused, 0.32 s (0.68 s on Windows). | yes |

## Measured

| | Linux | Windows VM |
|---|---|---|
| Sync of 7 items (§2): push, then pull | 25 ms, 32 ms | 760 ms, 850 ms |
| 10,000 tasks written in one `put_all` | 1.0 to 1.1 s | 2.0 s |
| 1,000 links, one write each | 0.37 s | 1.3 s |
| Open the store again | 8 to 10 ms | 105 ms |
| Query `status = todo` (2,000) | 1.4 ms | 2.0 ms |
| Query `ready` (1,001, from a chain of 1,000 dependencies) | 0.4 ms | 0.7 ms |
| Load those 2,000 tasks | 42 to 46 ms | 86 ms |
| Full-text search | 0.4 ms | 0.8 ms |
| One status change | 0.4 ms | 1.2 ms |
| First push of the 10,000 | 1.1 to 1.2 s | **57 s** (27.5 s with the folder excluded from Defender) |
| The sync right after it, one change | 0.23 s | 2.7 s |
| A push of one change after that, among 10,000 | 0.07 s | 0.8 s |
| A push of 100 changes | 0.12 s | 1.9 s |
| A sync with nothing new | 0.04 s | 0.34 s |
| *(round 2)* A new clone's first pull of the 10,000, opening included | 1.7 s | 7.5 s |
| *(round 2)* The same, of 1,000 | 0.19 s | 1.5 s |
| *(round 2)* A pull of one change | 0.05 s | 0.45 s |
| *(round 2)* 20 watchers: ready, and seeing one write | 0.14 s; 14 to 100 ms (median 47) | 2.1 s; 2 to 96 ms (median 23) |
| *(round 2)* 20 idle watchers' CPU, all together | under 0.1 s in 8 s | 0.016 s in 3 s |
| *(round 2)* 20 watchers' memory, all together | | 222 MB (11 MB each) |
| The remote, after `git gc` | 3.1 MB | 2.9 MB |
| The local store | 26 MB | 26 MB |
| 200 requests in the server (§7) | 20 ms | 89 ms |

- **Everything in the store is fast on both.** Writes, queries, search and loading cost at most twice as much on
  Windows.
- **Git is what Windows makes slow.** The spike counted git's processes: 318 for all nine sections, none per item. A
  sync starts about 10 to 15, whatever the number of items.
- **Where the first push's minute goes** *(round 2, traced with git's own timing, `GIT_TRACE_PERFORMANCE`)*: sidedb
  stores each changed document as a **loose object** (`git hash-object -w --stdin-paths`), and then
  `pack-objects` reads them all back for the push.

  | 10,000 items, Windows | Defender on | folder excluded | Linux |
  |---|---|---|---|
  | `hash-object -w --stdin-paths` | 19.8 s | 19.7 s | 0.44 s |
  | `pack-objects` during the push | 30.3 s | 3.0 s | 0.44 s |

  Writing a loose object costs Windows about 2 ms, whatever Defender does (writing 10,000 plain files takes 2 s), and
  it isn't syncing to disk (26 s with `core.fsync=none`). The same 10,000 blobs written through `git fast-import`, as
  one pack with no loose object, took **0.17 s** against 29 s. So the fix is sidedb's, and small: write a push's
  objects as one pack. Filed as **SDB-IN-1**.
- **Small pushes** *(round 2)*: the "2.7 s for one change" of the first round was the sync right after the first push,
  which reads every document back (`cat-file --batch`, 1.8 s). After that, a push of one change takes 0.8 s on
  Windows: no git command takes over 0.12 s, but each push starts about 30 git processes, at about 20 ms each there.
  Filed as **SDB-IN-2**, with ways to start fewer.
- **The first pull** *(round 2)*, the common case (a new machine, a new clone): 7.5 s for 10,000 items on Windows,
  1.5 s for 1,000, and 1.7 s and 0.19 s on Linux. Not traced; SDB-IN-1 says it may share the cause.
- **Blocking or not:** every sidedb call blocks its caller, a sync included: sidedb has no async API and no thread
  of its own. Whether atm waits for one is where atm calls it. A sync run by the service's watch, or through
  `spawn_blocking`, holds up no command and no request. A command that syncs on its own (`sync_if_due`, when no
  service runs) waits for it: about 0.8 s on Windows when a push is due. So commands leave the sync to the service
  when it runs, and `atm sync` is the one command that waits for one on purpose.
- **For atm, bearable today.** This project has about 1,100 tasks, so its conversion's first push would take about 6 s
  on Windows, and a new machine's first pull about 1.5 s.

## What it changes in the design

1. **sidedb's layout, not ours.** The data ref is `refs/sidedb/db/<name>`, and the local store is sidedb's own
   (`.git/sidedb/<hash>/`, shared by a clone's worktrees, never committed). The design's `refs/atm/data` and
   `.git/atm/items.sqlite` go. atm opens the database named `atm`. The remote is
   `git config sidedb.atm.remote`, and `sidedb.atm.sync manual` turns the schedule off.
2. **Sync is sidedb's schedule, run by whoever calls the store.** `sync_through` attaches a transport and a policy
   (every minute and 5 s after a write by default, backing off to 15 minutes while offline). The schedule is kept in
   the store, so two processes never sync at once.
   - **No background threads:** sidedb syncs only when a process calls the store.
   - **What runs it:** `atm service` keeps a watch, or calls `sync_if_due`, for each project on sidedb, which makes
     it the background sync of [§2.2](git-ref-store-design.md#22-the-parts-adr-013).
   - **When the service isn't running:** a command's own call pushes its write, and pulls when a sync is due.
   - **`atm sync`:** `store.sync()`.
3. **Undo of one change needs sidedb.** `revert_item` restores the whole item, so undoing a rename would also undo
   the status change made after it, a concurrent one from another machine included. *(Round 2)* atm can't do better
   on its own: a history commit names the fields it changed but not their values, and nothing reads an item as it was
   at a past commit. An undo that keeps later changes (other fields', and other edits in the same text, as Loro's own
   undo keeps them) is a sidedb feature: `Store::undo(item, commit)`. Filed as SDB-IN-3; A13 waits for it. `revert_to` stays for restoring a whole project from a past push.
4. **A clashing key isn't a concurrent write.** Two tasks keyed ATM-3 are two items. atm finds a clash with a query on
   `key` after a pull, and ADR-009's renumbering applies a rule every clone applies alike: the higher item ID takes
   the next free number.
5. **The author is atm's actor.** sidedb records the clone's git user, so an agent's writes would show as the
   person's. atm opens its stores `with_author` the actor it already resolves (an agent's session, or the person).
   sidedb calls the author a claim, not proof, the same as `tasks.json`'s `created_by` today.
6. **No link from a task to its sprint; counts from the task's side** *(rounds 2 and 3)*. A link to an item many
   others link to makes every write to them slow (section 14: 132 ms in a sprint of 2,000, 0.14 ms with no link), as
   sidedb derives the linked item again with all its neighbors, whatever it derives. So a task names its sprint in an
   indexed field, and no link. What is about one task (ready, blocked, its open comments) is derived on the task and
   queried. Counts of many tasks come from the task's side too: by queries on indexed fields (1.6 ms a sprint), or,
   incrementally, from an event each task derives (section 15: the project's counts in 0.84 ms, a sprint's in 4 ms,
   writes unchanged, right across clones). Never from a count derived or kept on the sprint (sections 10 and 13).

What it confirms, beyond those six:
- **"Ready" and "blocked" are sidedb's,** as CEL in the schema. They are computed again for a task's neighbors when
  one changes, and can be queried, so lists of ready tasks come straight from the index.
- **Upgrades don't need every machine at once.** A clone on an older atm reads, keeps and passes on the fields it
  doesn't know, and is refused only when it tries to write one. That refusal should tell its user to upgrade.
- **The change feed** can replace the file watchers, `ETag`s and the dashboard's polling: under 100 ms from a write in
  another process. *(Round 2)* With one watcher per agent too: each store checks the database every 100 ms, and 20
  idle watchers together used about 0.5% of one core on Windows, saw a write within 100 ms, and took 11 MB each.
- **Several agents on one task** *(round 2)*: in one clone, sidedb's transactions put their writes one after another
  (a write waits up to 5 s for another process's); across clones, Loro merges a note list, a text and the fields, and
  atm's rule settles a status. Nothing is lost either way, and a field both set apart is reported for atm's rules.
- **In atm-api,** a store per project behind a mutex, called through `spawn_blocking`, and a watch thread per
  project, are enough.

## What it didn't cover

- **macOS:** not run here. sidedb's CI runs its tests on `macos-15`. A run on a Mac belongs to ATM-1089.
- **`FolderTransport`,** history trimming at 1 MiB, and lens conversions of a field's type.
- **A native Windows machine:** the VM's figures, with Defender on, are what a developer's Windows machine and CI's
  runner are likely to be near, but were not compared with one.
- **Many replicas and long histories:** two clones, and items with a few changes each.

## For sidedb

Filed in its inbox (round 2, on the user's word in CR-441):
1. **SDB-IN-1, a push writes one pack, not loose objects:** 0.17 s against 29 s for 10,000 objects on Windows.
2. **SDB-IN-2, small pushes start fewer git processes:** remember what a push wrote, so the next sync doesn't read it
   back; read git config once per store; build the tree from the changed folders only.

3. **SDB-IN-3, undo of one commit, keeping later changes** (*What it changes* 3), which A13 needs: `Store::undo(item,
   commit)`, with `get_at` or before-and-after values in history as a nice-to-have.

Filed in round 3, on the user's word (CR-441 c23), as SDB-IN-4 to SDB-IN-7:
4. **SDB-IN-4, derive a neighbor again only when it needs it.** A write derives each linked item again with all of its own
   neighbors, even when its kind derives nothing (section 14: 132 ms a write under a sprint of 2,000). Skip a neighbor
   whose kind has no derived field and no event, and load a neighbor's neighbors only for an expression that reads
   them. With no hook's `derive` either, nothing need be loaded at all.
5. **SDB-IN-5, aggregates kept incrementally.** A count, or a sum, over the items linking to one (a sprint's tasks by status),
   kept by each change of a linking item, as the delta of its old and new contribution, rather than derived again over
   every neighbor (sections 10 and 13). The delta is computed on the merged item, so two replicas changing it apart
   can't count it twice, as counters kept by the application do (section 13).
6. **SDB-IN-6, events queried by their `what`, or grouped by it.** `EventQuery::what(...)`, or `event_counts` by `what`, so a
   sprint's counts come from the index rather than reading every event (section 15: 4 ms a sprint, against 0.84 ms for
   the project).
7. **SDB-IN-7, say in the docs that a `Counter` adds every replica's increments,** so counts an application keeps with them
   from its own reading of an item drift when two replicas count the same change (section 13).
