# Spike: sidedb 0.4 carries atm's data (ATM-1206)

[0.3's spike](sidedb-0.3-spike.md) (ATM-1126) found nothing in the way: a call's cost was flat in the database's size,
and counts and IDs came without loading items. sidedb 0.4.0 came out on crates.io on 2026-12-23. Its one theme is paged
reads (its ADR-009): every list returns a page with a position to go on from. It also reads a list by time from an
index, and makes an item's history cheap. This spike runs 0.3's program on 0.4, adds a section for what 0.4 adds, opens
a store 0.3 wrote, and ports atm's own sidedb store to 0.4 in a throwaway worktree to see what it breaks there.

**Result: go. Adopt 0.4 now; the port is small.**
- **Everything that held in 0.3 holds,** section by section, with the same results and the same times (*Measured*).
- **atm's store moves to 0.4 with two lines changed** (`.entries` on a page, and an item no longer a `Result` in a list)
  and six in its tests. atm-db's 389 tests pass on 0.4 as they did on 0.3: the task and inbox collections, the schema's
  derived values, lenses and CEL rules (key renumbering, the worker rule of ATM-1085), the sync interval from the
  project config, and the change feed.
- **Paged reads do what atm's lists need.** A page of 50 of 5,000 tasks loads in 1.9 ms. Positions hold while the list
  is written between pages: nothing read twice, nothing skipped.
- **The list by time is from an index.** The 20 last updated tasks of 10,000 come in 0.5 ms, against 200 ms loading and
  sorting them.
- **A store 0.3 wrote opens in 0.4.** The first open rebuilds the indexes, 1.35 s for 10,000 tasks, once. Then it reads
  and writes as before (6.6 ms to open).
- **One thing to know for undo:** an item's history merges one peer's writes that come close together into one
  revision (101 writes at once: 50 to 57 revisions; 5 ms apart: 101). ATM-1120's undo of one change has to plan for it.

- **sidedb:** `sidedb` 0.4.0 from crates.io (`=0.4.0`), with the same `loro` 1.21.1, `cel` 0.16.1 and `rusqlite` 0.44
  as 0.3 in the lock file. Rust 1.99.0, as before.
- **Measured on Linux,** the same developer machine as 0.3, release build. Two full runs, agreeing within 10% except
  where a range is given. Windows and macOS: not run (*What it didn't cover*).
- **The code:** [`spikes/sidedb-0.4/`](../spikes/sidedb-0.4/), 0.3's spike on 0.4's API, with section 19 (paged reads, a
  list by time, a long history) and section 20 (a store 0.3 wrote). It is a workspace of its own that CI never builds.
  `cargo run --release --manifest-path spikes/sidedb-0.4/Cargo.toml -- <an empty folder>` runs it all again. What 0.4
  changed comes from its changelog, docs.rs and ADR-009, and the compiler.

## What 0.4 changed

From its changelog and ADR-009:
- **Breaking:** `Items::list`, `Items::ids` and `Events::list` return a `Page` (`entries`, and `next`: the position to
  go on from, or none), not an iterator of results. An item read in a list is no longer a `Result` of its own.
- **Breaking:** `Items::search` takes a `SearchQuery`, `Items::history` a `HistoryQuery`, and `Database::log` a
  `LogQuery`. Each has `limit` and `after`. A limit of 0 is refused. Search returns 1,000 matches a page unless given
  more; the other lists return everything when no limit is given.
- **Breaking, the CLI:** `sidedb log` lists every sync without `--limit` (it stopped at 100). `item list` and
  `item ids` print a `next` line when `--limit` leaves items out.
- **Added:** paged reads with a `Position` and `after`, for items, events, search, history and the log. A position is
  the last entry's sort key and ID, as text (`Display` and `FromStr`), good in any copy of the database and with other
  filters, refused with another order or another kind of list. A search's position is a count of matches read, so a
  new text can repeat or skip matches.
- **Added:** `Query::order` (`Order::Id`, `Creation`, `CreationNewestFirst`, `LastUpdate`, `LastUpdateNewestFirst`).
- **Changed:** a list by time is read from an index, not sorted at query time.
- **Fixed:** an item's history costs by its revisions, not its document's length (the changelog: 171 ms to 1.1 ms for
  1,000 revisions).
- **Stored data:** documents are unchanged. Each index is rebuilt once, on the first open by 0.4.

## What held

The same sections as 0.3's spike, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 17 to 22 ms, opened by name on the other clone before its first pull | yes |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 96 to 97 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.3 to 5.6 s later, its feed 5.2 to 5.3 s | yes |
| 6 | 10,000 tasks | yes, as 0.3 (*Measured*) |
| 7 | In an async server: 200 requests in 25 ms, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, 80 to 85 ms a write | as 0.3: the design never derives over neighbors |
| 16 | Aggregates: right, 0.44 ms a write, queryable, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 48 to 64 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: nothing lost apart or at once (200 notes from four processes in 0.35 to 0.45 s) | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as 0.3 |
| 14 | A link to a big item: 0.23 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right, one sprint's in 0.3 ms | yes |
| 17 | Database revisions: the log (now a `LogQuery`), a read at a revision, a revert | yes |
| 18 | What a write costs: flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | **new, yes** (below) |
| 20 | A store written by 0.3, opened by 0.4 | **new, yes** (below) |

## Measured

| | 0.2 | 0.3 | 0.4 |
|---|---|---|---|
| 10,000 tasks in one transaction | 1.25 to 1.38 s | 1.29 to 1.45 s | 1.26 to 1.27 s |
| 1,000 links, one write each | 4.5 to 4.6 s | 0.42 to 0.48 s | 0.43 s |
| Open the database again | 6.4 to 6.7 ms | 3.4 to 5.0 ms | 3.9 ms |
| Query `status = todo` (2,000), counted | 56 to 60 ms (items) | 1.6 to 2.1 ms | 1.1 to 1.9 ms |
| Query `ready` (1,001) | 26 to 27 ms | 0.41 to 0.45 ms | 0.42 to 0.43 ms |
| Load those 2,000 tasks | 59 ms | 54 to 56 ms | 54 ms |
| Full-text search | 4.0 ms | 0.55 ms | 0.52 to 0.53 ms |
| One status change (§6) | 3.5 to 4.0 ms | 0.52 to 0.54 ms | 0.54 ms |
| 200 requests in the server (§7) | 323 to 362 ms | 28 to 29 ms | 25 ms |
| A status change, the sprint's counts as aggregates | 3.9 to 4.1 ms | 0.39 to 0.40 ms | 0.40 to 0.41 ms |
| A status change at 10,000 tasks, sync scheduled (§18) | 3.5 to 3.6 ms | 0.24 to 0.29 ms | 0.24 ms |
| A read of one item at 10,000 (§18) | 3.1 to 3.2 ms | 0.05 to 0.06 ms | 0.05 ms |
| Counting 10,000 matches; their IDs (§18) | | 0.42 ms; 0.70 to 0.77 ms | 0.41 ms; 0.82 ms |

**Section 19, what 0.4 adds,** at 10,000 tasks, 5,000 of them to do:

| | Two runs |
|---|---|
| The first page of 50 to do, loaded | 1.9 ms |
| Every page of 50 after it (100 pages) | 203 to 207 ms, 2.0 ms a page |
| The same 5,000 in one list, no limit | 100 to 104 ms, no `next` |
| A page of 500 IDs | 0.67 to 0.68 ms |
| The 20 last updated, `Order::LastUpdateNewestFirst` | 0.50 to 0.52 ms |
| The same, loading and sorting every task | 201 to 211 ms |
| A search page of 50 (every task matches) | 7.3 to 7.5 ms |
| The history of an item written 1,001 times | 2.3 to 2.6 ms (909 to 914 revisions listed) |
| Its 20 newest revisions (`newest_first().limit(20)`) | 1.9 to 2.3 ms |

- **Positions hold across writes.** Between the first page of 100 and the rest, 10 tasks already read and 10 not yet
  read left the filter and 10 new ones joined it. The pages read every untouched task once, none twice, kept the 10
  already read, left out the 10 that had left and read the 10 new ones (their IDs sort last). That is ADR-009's
  promise for a list by ID.
- **A page costs what loading its items costs.** 50 items in 2 ms, the same 40 µs an item as a whole list (100 ms for
  5,000). Paging all of a list costs twice the one list, so a view pages what it shows, not to read everything.
- **A position is taken by another filter of the same order:** a list's position given to an IDs query without the
  status filter was taken, as ADR-009 says.
- **An item's history merges close writes.** 1,001 writes in a loop listed 909 to 914 revisions; 101 writes at once
  listed 50 to 57, and 101 writes 5 ms apart listed all 101. Writes by one peer close together are one revision, so a
  revision isn't always one atm command's change. Not filed: it may be Loro's change merging and intended. ATM-1120
  checks it before it designs undo on revisions (*For sidedb*).

**Section 20, a store 0.3 wrote** (0.3's spike's section 10: 10,003 tasks, 6 sprints), opened by 0.4:

| | |
|---|---|
| The first open, and a count | 1.35 s (the indexes rebuilt) |
| Then a count and the 20 last updated | 1.5 ms |
| Opened again | 6.6 ms |

## What it changes in atm

**What it breaks:** only the calls atm's store makes through a list. `SidedbStore::ready_ids` reads `ids(…).entries`;
`counts` iterates the sprints' page without a `Result` per item. The tests read `.entries` where they pass IDs to
`Items::show`, and iterate an events page. atm's store uses neither search, history nor the log yet. The change feed
(`Database::changes`), the schema and stored data are unchanged. A store written by 0.3 opens, once slower.

**What it fixes, or lets atm build without code of its own:**
1. **Long lists page from sidedb.** The dashboard's task list and board, and `atm task list` on a big project, can load
   a page and go on from its position, rather than load everything (ATM-1087, ATM-1166). Before 0.4 a list could only
   be cut with `limit`, and the next page was atm's to find.
2. **"Recently updated" and "recently created" are an order, not a sort.** A view of the last updated tasks reads
   `Order::LastUpdateNewestFirst` with a limit, in 0.5 ms at 10,000 tasks. atm sorts its views itself today; the views
   that sort by time can ask sidedb instead, once on sidedb (ATM-1087).
3. **Search pages** (`SearchQuery`, 1,000 matches a page by default): `atm task list --search` (ATM-1166) reads a page,
   and says when more match.
4. **History is cheap and pages, newest first** (`HistoryQuery::newest_first().limit(n)`): a task's history in the
   dashboard and undo (ATM-1120) read the latest revisions in 2 ms, however long the history.
5. **The log lists every sync** and pages (`LogQuery`), for a project's history of syncs.

**Derived calculations atm could leave to sidedb:** none new in 0.4. 0.3's are unchanged: ready, blocked, waiting and
open issues derived per task, the sprints' counts as aggregates, events for counts over time. Sorting by time is the
one more thing atm no longer has to do itself on sidedb (point 2). The views stay atm-lib's data objects (ATM-1198);
only how a store fills them changes.

**Unchanged from 0.3:**
- one feed per watcher (section 11: 20 watchers cost almost nothing), so one per review watch and one for the
  dashboard, as ATM-1082 planned;
- the project config's sync interval (`store.sync_interval`, to be named under `atm.db.*` with the config of
  ATM-1191's answer) and database name, read at the root and given to the store;
- the resolve rules in the schema: the status order, the worker's earliest take (ATM-1085), keys renumbered by atm
  after a merge reports a clash.

## What atm should adopt, as tasks

1. **atm on sidedb 0.4.0** (new, P1): the dependency moved to `=0.4.0`, the two store lines and the tests ported, as
   the throwaway worktree did. deny.toml is unchanged (the same dependencies). Nothing waits for it to be correct, but
   the tasks below use 0.4's API. `cargo deny check` fails on 0.4 exactly as on 0.3: loro 1.21 brings xxhash-rust
   (BSL-1.0, not allowed) and heapless 0.7.17 (nine unsound advisories). That is ATM-1089's, with a deny.toml decision.
2. **ATM-1166, search from sidedb's index:** through `SearchQuery`, a page at a time. Depends on 1.
3. **ATM-1120, a task's history and undo:** through `HistoryQuery`, newest first and paged, and with the merging of
   close writes in mind. Depends on 1.
4. **ATM-1087, the dashboard on sidedb:** long lists by page and position, "recently updated" by `Order`. Depends on 1.

## What it didn't cover

- **Windows and macOS:** not run, as before. Nothing in 0.4 is platform-specific; 0.3's Windows run is still owed.
- **A store written by 0.4 opened by 0.3.** The documents are unchanged, so two clones on 0.3 and 0.4 should sync; a
  clone going back to 0.3 locally wasn't tried.
- **Event and log pages across a sync,** and a search's position after a new text (ADR-009 says it can repeat or skip).
- As before: trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing.

## For sidedb

- **Nothing broken.** 0.4 does what its changelog and ADR-009 say, measured above.
- **A question, not filed:** an item's history lists one revision for writes by one peer close together (section 19).
  Is that intended, and is the window documented? An application that undoes "the last change" needs to know.
- **Still open from 0.2's report, not filed:** a handle that never syncs on its own, and `Change` as JSON. 0.4 changed
  neither. Filing them is your call, as before.
