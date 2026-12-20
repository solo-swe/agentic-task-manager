# Spike: sidedb 0.3 carries atm's data (ATM-1126)

[0.2's spike](sidedb-0.2-spike.md) (ATM-1125) found one cost: every call took about 3 ms at 10,000 tasks, and a query
could only count by loading every match. Those findings were filed as SDB-IN-9 and SDB-IN-8. sidedb 0.3.0 came out on
crates.io on 2026-12-18 with both fixed, and nothing else changed. This spike runs 0.2's program on 0.3, counts with the
new calls where 0.2 loaded items, and sets the numbers beside 0.1's and 0.2's.

**Result: go, and the cost 0.2 had is gone.**
- **A call's cost no longer grows with the database.** A read of one item takes 0.03 ms at 1,000, 10,000 and 30,000
  tasks alike (0.2: 0.43, 2.7 and 9.1 ms). A status change at 10,000 takes 0.24 to 0.29 ms (0.2: 3.5 ms; 0.1: 0.4 ms).
- **A query counts, or returns IDs, without loading anything.** `Items::count` counts 10,000 matches in 0.43 ms, where
  loading them takes 210 ms. `Items::ids` lists them in 0.7 ms.
- **What 0.2 slowed is back at 0.1's speed:**
  - the server's 200 requests take 28 ms (0.2: 340 ms; 0.1: 20 ms);
  - 1,000 links take 0.45 s (0.2: 4.5 s; 0.1: 0.37 s);
  - a sprint's counts by queries take 1.5 ms (0.2: 60 ms; 0.1: 1.6 ms).
- **Everything that held in 0.2 still holds,** with the same results, section by section.

Nothing in it is a problem for atm. What 0.2's spike proposed and wasn't filed (a handle that never syncs on its own,
`Change` as JSON) is still open.

- **sidedb:** `sidedb` 0.3.0 from crates.io (`=0.3.0`), with the same `loro` 1.21.1, `cel` 0.16.1 and `rusqlite` 0.44
  as 0.2 in the lock file. Rust 1.99.0, as before.
- **Its one breaking change:** `Items` gains `ids` and `count`, which only an application implementing `Items` itself
  has to add. Stored data is unchanged: 0.2 and 0.3 open each other's files. The spike's code built unchanged.
- **Measured on Linux,** the same developer machine as 0.2, release build. Two full runs, plus a second run of the
  write costs, all agreeing within 10% except where a range is given.
  - **Windows:** not run yet. It needs the Windows VM started (*What it didn't cover*).
  - **macOS:** not run, as before.
- **The code:** [`spikes/sidedb-0.3/`](../spikes/sidedb-0.3/), 0.2's spike with its counts and IDs on the new calls,
  0.2's loading count kept beside them for comparison, and two lines added to section 18 (below). It is a workspace of
  its own that CI never builds. `cargo run --release --manifest-path spikes/sidedb-0.3/Cargo.toml -- <an empty folder>`
  runs it all again. What 0.3 changed comes from its changelog and docs.rs, and the compiler.

## What 0.3 changed

From its changelog:
- **Added:** `Items::ids(&Query)` and `Items::count(&Query)`, and the CLI's `sidedb item ids` and `sidedb item count`.
  Both match what `Items::list` returns: the same deleted items, order and limit. **SDB-IN-8.**
- **Fixed:** a call's cost no longer grows with the database. **SDB-IN-9,** and what 0.2's spike traced:
  - no call reads every item's version any more;
  - the database's record is decoded once, not twice;
  - the sync schedule is read only when a sync can run;
  - the first unpushed write is found by scanning from the last push.
- **Fixed:** a restore no longer leaves every restored item's ID in the database's record.

## What held

The same sections as 0.2's spike, with the same results; only the times changed (*Measured*).

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 21 ms, opened by name on the other clone before its first pull | yes |
| 3 | Writes made apart: the status settled by the resolve rule and not reported; `name` reported once, the same value kept on both | yes |
| 4 | The change feed: another process's write seen 95 ms after it returned (0.2: 97 to 98) | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.4 to 5.5 s later, its feed 5.4 s | yes |
| 6 | 10,000 tasks | yes, faster (*Measured*) |
| 7 | In an async server: 200 requests, 28 to 29 ms, the watch thread saw all 50 writes | yes, **back to 0.1's speed** |
| 10 | Sprint stats derived over neighbors: right, 81 to 86 ms a write | still too slow; the design never derives over neighbors |
| 16 | Aggregates: right, 0.4 to 0.5 ms a write, queryable, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 48 to 59 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: nothing lost apart or at once (200 notes from four processes in 0.43 to 0.47 s) | yes |
| 13 | Counts kept as writes go: the counters still drift on two clones and a repair fixes them; the local view stays right | as 0.2 |
| 14 | A link to a big item: 0.22 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right, one sprint's in 0.3 ms | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs | **yes: SDB-IN-9 fixed it** |

## Measured

| | 0.1 | 0.2 | 0.3 |
|---|---|---|---|
| Sync of 7 items: a's push | 25 ms | 22 ms | 21 ms |
| 10,000 tasks in one transaction | 1.0 to 1.1 s | 1.25 to 1.38 s | 1.29 to 1.45 s |
| 1,000 links, one write each | 0.37 s | 4.5 to 4.6 s | **0.42 to 0.48 s** |
| Open the database again | 8 to 10 ms | 6.4 to 6.7 ms | 3.4 to 5.0 ms |
| Query `status = todo` (2,000) | 1.4 ms (IDs) | 56 to 60 ms (items) | **1.6 to 2.1 ms (counted)** |
| Query `ready` (1,001) | 0.4 ms | 26 to 27 ms | **0.41 to 0.45 ms** |
| Load those 2,000 tasks | 42 to 46 ms | 59 ms | 54 to 56 ms |
| Full-text search | 0.4 ms | 4.0 ms | 0.55 ms |
| One status change (§6: links, full schema) | 0.4 ms | 3.5 to 4.0 ms | **0.52 to 0.54 ms** |
| First push of the 10,000 | 1.1 to 1.2 s | 0.45 to 0.47 s | 0.43 s |
| A push of one change after it | 0.07 s | 0.052 s | 0.048 s |
| A push of 100 changes | 0.12 s | 0.082 s | 0.075 s |
| A sync with nothing new | 0.04 s | 0.032 s | 0.030 s |
| A new clone's first pull of the 10,000 | 1.7 s | 1.77 s | 1.85 s |
| A pull of one change | 0.05 s | 0.047 to 0.049 s | 0.041 s |
| 20 watchers: ready; seeing one write | 0.14 s; median 47 ms | 0.09 s; median 67 to 69 ms | 0.09 s; median 48 to 59 ms |
| The remote after `git gc`; the local store | 3.1 MB; 26 MB | 3.2 MB; 26 MB | 3.5 MB; 26 MB |
| 200 requests in the server (§7) | 20 ms | 323 to 362 ms | **28 to 29 ms** |
| A status change under a sprint of 2,000 deriving its counts | 175 ms | 84 ms | 76 to 86 ms |
| The same, the sprint deriving nothing | 132 ms | 3.5 ms | **0.22 ms** |
| The same, the counts as aggregates | | 3.9 to 4.1 ms | **0.39 to 0.40 ms** |
| A sprint's counts: queries; events by group | 1.6 ms; 4 ms | 59 to 61 ms; 3.1 ms | **1.4 to 1.6 ms; 0.29 to 0.33 ms** |
| The project's counts, four queries | 3.8 ms | 223 ms | **3.4 to 3.6 ms** |

**Section 18, what one call costs,** in a database of that many tasks, 0.3 (0.2's in brackets):

| | 100 | 1,000 | 10,000 | 10,000 in memory |
|---|---|---|---|---|
| A status change, sync scheduled | 0.22 to 0.30 ms (0.64 to 0.75) | 0.26 to 0.28 ms (0.78) | 0.24 to 0.29 ms (3.5 to 3.6) | 0.21 to 0.27 ms (2.7 to 2.8) |
| A read of one item | 0.05 to 0.06 ms (0.35 to 0.50) | 0.05 to 0.06 ms (0.53) | 0.05 to 0.06 ms (3.1 to 3.2) | 0.024 ms (2.3) |
| A query matching one task | 0.05 to 0.06 ms (0.40 to 0.48) | 0.05 to 0.06 ms (0.58) | 0.05 to 0.07 ms (3.1 to 3.2) | |
| Counting every task: `Items::count` | 0.02 ms | 0.06 ms | **0.42 to 0.44 ms** | 0.43 to 0.46 ms |
| Their IDs: `Items::ids` | 0.02 ms | 0.08 to 0.10 ms | 0.70 to 0.77 ms | |
| Every one loaded, as 0.2 had to | 4.1 to 5.0 ms (4.4 to 5.5) | 23 ms (22) | 194 to 223 ms (194 to 200) | (175 to 179) |
| A query with `limit(10)` | 0.02 to 0.05 ms (0.78 to 1.2) | 0.03 to 0.05 ms (1.0) | 0.04 to 0.07 ms (4.0 to 4.3) | |

**Section 18b, where 0.2's cost came from,** a read of one item, run again:

| | 1,000 tasks | 10,000 | 30,000 |
|---|---|---|---|
| never pushed | 0.037 ms | 0.030 ms | 0.031 ms |
| just pushed | 0.029 ms | 0.029 ms | 0.031 ms |
| pushed, sync manual | 0.025 ms | 0.028 ms | 0.027 ms |
| *0.2: pushed, sync manual* | *0.43 ms* | *2.7 ms* | *9.1 ms* |

- **The cost per call is flat.** A read costs the same at 30,000 tasks as at 1,000, pushed or not, in any sync mode:
  both of 0.2's causes are gone (the per-call read of every version, and the change-log scan before the first push).
  A status change at 10,000 is now faster than 0.1's (0.24 against 0.4 ms).
- **Counting costs almost nothing.** 0.4 ms for 10,000 matches, against 200 ms loading them. Loading items costs what
  it did, about 20 µs an item, so the speed-ups come from not loading.
- **Git is as in 0.2:** the pushes and pulls are within a few milliseconds of 0.2's. 0.3 didn't touch them.
- **One small thing, not worth filing.** In 0.2's table, sync manual looked slower than scheduled. In 0.3 it still
  does (0.36 against 0.24 ms), so the spike checked whether the mode is the cause. It isn't. A task's first status
  change costs about 0.29 ms in either mode, and its second and third about 0.38 ms, the mode set from the start or
  not. Section 18 measures the manual mode on each task's second change. An item's history adds about 0.1 ms to a
  write, which is fine.

## What it changes in the design

Against [the design](git-ref-store-design.md) and 0.2's spike's *What it changes*:
1. **A call's cost is no longer something atm designs around.** 0.2's report said its 3 ms a call was "bearable today"
   for a project of this size, a command making a handful of calls. At 0.03 to 0.3 ms a call, flat in the database's
   size, a command or a view can make as many as it needs. Nothing in the design batches calls to save cost, so
   nothing is removed. The caveat just goes.
2. **A filter's count and the list views use `count` and `ids`.** The dashboard's "12 tasks match" is
   `Items::count(&query)`, and a long list can page through `Items::ids` and load only what is shown. Before 0.3 both
   loaded every match.
3. **The sprint's counts stay aggregates** (0.2's point 1). Queries would now do too (1.5 ms for a sprint's four counts),
   but aggregates are read with the sprint, can be queried (`open = 0`) and are right across clones, for 0.2 ms more a
   write. The events stay for counts over time. Never derive a count over the neighbors (76 to 86 ms a write).
4. **Unchanged from 0.2:**
   - a due sync can run inside any call, a read included (0.2's *What it changes* 3);
   - atm writes bulk changes as JSON lines itself (0.2's point 6);
   - undo of one change is atm's to build (0.2's point 5).

## What it didn't cover

- **Windows.** 0.2's per-call cost was three times Linux's there (8.7 ms at 10,000), so the fix should matter most on
  Windows. The probe and the pushes are ready to run in the Windows VM (`-- probe <folder>`, `-- push <folder> 10000`).
  It needs the VM started.
- **macOS:** not run, as before.
- **A store written by 0.2 opened by 0.3:** the changelog says they open each other's files. Each run here started from
  empty folders.
- As in 0.2: trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing, and long histories.

## For sidedb

- **SDB-IN-8 and SDB-IN-9 are done,** as measured above. They can be closed in sidedb's inbox, on your word.
- **Still open from 0.2's report, not filed:**
  - 3, a handle that never syncs on its own;
  - 4, `Change` as JSON (`Serialize`, or a documented line format for `Items::import`).

  0.3 didn't change either. Filing them is your call, as before.
- **Nothing new to propose.**
