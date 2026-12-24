# Spike: sidedb 0.7 carries atm's data (ATM-1271)

[0.6's spike](sidedb-0.6-spike.md) (ATM-1248) moved atm to 0.6 (ATM-1249). sidedb 0.7.0 came out on crates.io on
2026-12-24. Its theme is how a database is opened and synced (its ADR-012). It delivers what atm asked for:
- **the cursor after the latest change, without reading an item** (SDB-IN-16), what ATM-1257's page stamp waits for;
- **a batch of writes with one sync**;
- **a handle that syncs only when asked** (the "handle that never syncs on its own" of 0.2's spike).

This spike runs 0.6's program on 0.7 and adds a section for those three. It opens a store 0.6 wrote, and ports atm's
stores to 0.7 in a throwaway worktree, where it also measures a dashboard page with the new cursor as its stamp.

**Result: go. Adopt 0.7 now. atm needs a small port, and ATM-1257 is unblocked.**
- **Everything that held in 0.6 holds,** section by section (*What held*).
- **atm doesn't compile on 0.7 unchanged, but the port is mechanical:** databases are opened and created by name, and
  a sync now names when it runs. That is 3 production files and 8 test files, about 30 lines. atm-db's, atm-fs's and
  atm-review's 940 tests then pass.
- **`Database::cursor()` answers in 6.5 µs at 5,000 or 10,000 tasks.** 0.6's way, reading every change for the last
  cursor, takes 101 ms at 5,000 and 204 ms at 10,000. Both ways give the same cursor. It moves on a write, by this
  handle or another, and the feed after it has exactly that write.
- **A dashboard page on sidedb at 5,000 tasks takes 0.05 s, down from 0.56 s,** with atm's stamp read from
  `cursor()`, a one-line change. No request reads every task. Pages on sidedb are now faster than on files (0.09 s).
- **A batch makes one push.** 100 status changes, with a sync due after each write: 1.9 s and 99 pushes one at a time,
  50 ms and 1 push in a batch.
- **A manual handle never pushes on its own.** 20 writes on it make no push, and dropping it makes none. Its `sync()`
  pushes once when a sync is due.
- **A store 0.6 wrote opens in 0.7 at once,** with no rebuild (7 ms for 10,003 tasks). 0.6 opens it again after 0.7
  wrote to it. No format change.

- **sidedb:** `sidedb` 0.7.0 from crates.io (`=0.7.0`). Its dependencies are 0.6's (`loro` =1.21.1, `cel` =0.16.1,
  `rusqlite` 0.44), with the same Apache-2.0 license, and it needs Rust 1.99, as before.
- **Measured on Linux,** the same developer machine as 0.3 to 0.6, release build. The figures above come from section
  24 run alone (`new <folder>`), the benchmark alone, and the store's two opens alone. The full run went alongside a
  build of atm, so its timings aren't comparable with 0.6's table, only what each section found. Windows and macOS:
  not run (*What it didn't cover*).
- **The code:** [`spikes/sidedb-0.7/`](../spikes/sidedb-0.7/), 0.6's spike on 0.7's API: the renames, section 22's
  title, and section 24 (`src/new07.rs`). It is a workspace of its own that CI never builds.
  `cargo run --release --manifest-path spikes/sidedb-0.7/Cargo.toml -- <an empty folder>` runs it all again, and
  `-- new <an empty folder>` section 24 alone. What 0.7 changed comes from its changelog and docs.rs (read by web
  fetch, as before), and from the compiler.

## What 0.7 changed

From its changelog and docs.rs:
- **Breaking: databases are opened and created by name** (ADR-012):
  - `repo.database(Some("tasks"))` is `repo.database("tasks")`, and `repo.database(None)` is
    `repo.default_database()`;
  - `repo.create("tasks", None)` is `repo.create("tasks")`, and `repo.create("tasks", Some(&schema))` is
    `repo.create_with("tasks").schema(&schema).build()`.
- **Breaking: `Database::sync` takes no options and syncs only if a sync is due.** `sync_with` takes the options, and
  `SyncOptions::now()` replaces the old default. `Repository::sync` changed the same way.
- **Breaking: a sync returns `Option<SyncReport>`,** `None` when none was due. A due sync that the remote failed is
  an error.
- **Breaking:** `SyncMode::Manual` databases are synced by `sync()` when a sync is due, so `sidedb sync --if-due`
  includes them.
- **Breaking, for an application implementing the traits itself:** `Repository` requires `open_database`,
  `create_database` and `sync_with`, and `Database` requires `cursor`, `batch` and `sync_with`.
- **Added: `Database::cursor()`,** the cursor after the latest change, without reading an item, "in microseconds
  whatever the database holds". It is for telling whether an answer still holds, or starting a feed from now
  (`ChangesQuery::since`).
- **Added: `Database::batch(|db| { … })`:** several operations with no sync between them, then one sync if one is
  due. It isn't a transaction: an error undoes no write.
- **Added: a handle that syncs only when asked,** `repo.database_with("tasks").sync(SyncControl::Manual).build()`.
  None of its methods syncs, nor a followed feed, nor dropping it; `sync()` and `sync_with` do.
- **Changed:** a schema change, and the deletion or restore of an empty database, move the feed's cursor without an
  update. A schema change is a pending write until a sync pushes it.
- **No format change** is named, and none showed (section 22).

## What held

The same sections as 0.6's spike, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 20 ms, opened by name on the other clone before its first pull | yes |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once as a `Clash`; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 95 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule (now `sync()`, which syncs when due): the other clone has the write 5.3 s later, its feed 5.0 s | yes |
| 6 | 10,000 tasks | yes |
| 7 | In an async server: 200 requests, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, 85 to 100 ms a write | as 0.6: the design never derives over neighbors |
| 16 | Aggregates: right, 0.4 ms a write, queryable, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 66 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: nothing lost apart or at once (200 notes from four processes in 0.26 s) | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as 0.6 |
| 14 | A link to a big item: 0.18 to 0.22 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right, one sprint's in 0.3 ms | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs: flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | yes (101 writes at once: 25 revisions) |
| 21 | 0.5's clashes, recovery told, search by kind and in lists | yes |
| 22 | A store written by 0.6, opened by 0.7, and by 0.6 again | **yes** (below) |
| 23 | 0.6's orders by the task's own fields, lists by their elements, counts by value | yes, each page the same as atm's sort |
| 24 | The cursor without a read, batch, a handle that syncs only when asked | **new, yes** (below) |

## Measured

**Section 24, what 0.7 adds**, run alone:

| | 5,000 tasks | 10,000 tasks |
|---|---|---|
| The last cursor, every change read (0.6's way, atm's stamp today) | 101 ms | 204 ms |
| `Database::cursor()` | 6.6 µs | 6.5 µs |
| The same cursor both ways | yes | yes |
| After a write by this handle: moved, one change after the old cursor, the feed's last | yes | yes |
| After a write by another handle on the clone | moved | moved |

| 100 status changes, a sync due after each write | |
|---|---|
| One write at a time | 1.9 s, 99 pushes |
| In one `batch` | 50 ms, 1 push |

| A `SyncControl::Manual` handle, a sync due after each write | |
|---|---|
| 20 writes | 4.5 to 5 ms, no push |
| Then `sync()` | 20 items pushed in 23 ms, one push |
| `sync()` again, nothing written | none due |
| `sync_with(now)` after one more write | 1 pushed |
| Dropped | no push |

**atm's dashboard page on sidedb** (`node tests/scripts/bench.mjs --page --sizes 5000`, release builds), its stamp
read from `cursor()` in the throwaway port:

| 5,000 tasks | 0.6, atm today | 0.7, the stamp from `cursor()` |
|---|---|---|
| The board's page, first and after | 0.56 s | 0.05 s, 0.05 s |
| The project's load | | 0.04 s |
| Every task read for it | twice a page | never |
| The same on the file store | 0.09 s | 0.09 s |

**Section 22, a store 0.6 wrote** (0.6's spike's section 10: 10,003 tasks, 6 sprints), opened by 0.7:

| | |
|---|---|
| The first open, and a count | 6.7 ms (nothing rebuilt; 0.6 took 1.3 s over a 0.5 store) |
| Then a count and the 20 last updated | 1.0 ms |
| Opened again | 8.5 ms |
| Opened by 0.6 after 0.7 wrote to it | taken: 6.6 ms, its reads and writes as before |

## What it changes in atm

**What it breaks:** the build. atm's stores call the renamed methods:
- `crates/atm-db/src/sidedb.rs`: `repo.database(Some(…))` twice and `repo.create(…, Some(&schema))`;
- `crates/atm-review/src/sidedb/store.rs`: the same three, and two syncs with `SyncOptions::new()` (the repository's
  first sync and a new database's), which become `sync_with(&SyncOptions::new().now())`, the old meaning;
- `crates/atm-fs/src/sidedb.rs`: one `create` in its tests;
- tests in atm-fs (`sidedb/feed/tests.rs`, `feed/integration_tests.rs`, `lines/tests.rs`), atm-db
  (`sidedb/tests.rs`, `sidedb/schema/tests.rs`) and atm-review (`sidedb/schema/tests.rs`, `store/tests.rs`,
  `store/integration_tests.rs`).

Nothing else changes meaning for atm. It implements neither trait. Its schedule (`atm.db.sync.interval`,
`Settings::sync_every`) is unchanged. Its own syncs asked for one now, and `now()` says so. A store moves between 0.6
and 0.7 both ways, unlike 0.4 to 0.5.

**What it fixes, or lets atm build without code of its own:**
1. **ATM-1257, a page served without reading every task,** waited on SDB-IN-16, which 0.7 delivers. The store's
   `latest_cursor` becomes `db.cursor()`. The stamp is the same cursor (section 24), so an `ETag` given by 0.6's atm
   still matches. The snapshot's read, kept for what needs every item, no longer serves the stamp. With it, the
   benchmark's sidedb page goes from 0.56 s to 0.05 s and reads nothing whole. ATM-1257's check (`bench --page
   --check`: no page reads every task) can pass.
2. **atm's writes in one batch.** One change of atm's is up to two imports (the tasks', then the inbox's) and the
   links after them. On sidedb's schedule, each can start a push when a sync is due. In `batch` they make one, which
   also writes the change to the remote as one revision.
3. **A server whose handles sync only when atm asks.** atm's server (`atm service`) holds a handle per project for
   hours and follows its feed. On a manual handle, no request and no feed waits on a push. The server then syncs each
   project on its schedule itself (`sync()` when due, on its own thread). The CLI's handles stay on sidedb's
   schedule: a command that ran with no server running still has its writes pushed. That is the split 0.2's spike
   asked for, and Hakan's note on SDB-IN-16's reply: atm syncs when needed, and a CLI call or another process
   syncing reaches the server as a change anyway.

**What stays atm's own:** the snapshot of every item, for the CLI's whole-project reads and the views not yet paged
(ATM-1253, ATM-1223's pages and counts, ATM-1250's tallies, ATM-1087). Each is still worth doing on its own merits.
0.7 makes a page's stamp cheap; it doesn't page anything by itself.

## What atm should adopt, as tasks

1. **atm on sidedb 0.7.0** (new, P1): the pin moved to `=0.7.0`, and the port above, with no behavior change. deny.toml
   is unchanged (the same dependencies). `cargo deny check` fails as before, on loro's xxhash-rust and heapless 0.7,
   which is ATM-1089's. The release notes: a project's sidedb store opens as before, and an atm on 0.6 can still open
   it.
2. **ATM-1257, the page's stamp from `Database::cursor()`:** unblocked, on 1. Its remaining part is the one line,
   its tests, and the benchmark's check turned on.
3. **One change of atm's, one batch** (new, P2, on 1): `SidedbStore`'s write, and the review store's, in
   `Database::batch`.
4. **The server's handles sync only when atm asks** (new, P2, on 1): the server's project handles opened with
   `SyncControl::Manual`, and synced by the server on the project's interval. The CLI keeps sidedb's schedule. The sync
   line (ATM-1215, ATM-1228) reads the same status.
5. **A sync interval sidedb refuses is named, not dropped** (new, P3, bugfix): atm takes any interval from sidedb's
   shortest up (`SyncInterval::parse`, 3600 s in its own test), but sidedb refuses one over its backoff cap (900 s),
   and `SyncInterval::schedule` drops the refusal, so the replica silently keeps sidedb's default. `atm doctor` names
   such an interval, and the store says when it couldn't set one.

## What it didn't cover

- **Windows and macOS:** not run, as before. Nothing in 0.7 is platform-specific.
- **atm's full suites on the port:** the store crates' 940 tests and the page benchmark ran. The CLI suite and the
  e2e run with task 1.
- **A batch with a failing write:** the changelog says it isn't a transaction (an error undoes no write). atm's write
  plans import first and link after, so a failure leaves what a failure leaves today.
- **A schema change's cursor move without an update,** and a schema change as a pending write: atm upgrades its
  schema on open, so a page's stamp moves once then.
- As before: trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing.

## For sidedb

- **Nothing broken.** 0.7 does what its changelog says, measured above. SDB-IN-16 is answered, and SDB-IN-16's
  measured 0.9 s was a debug build and a whole request: on release, one full read was about 240 ms, of which
  `changes()` was about 195 ms.
- **A note, not filed:** `Settings::sync_every` refuses an interval over the backoff cap
  (`InvalidPolicy("a backoff cap of 900s is under the interval, 3600s")`). Whether the cap should follow a longer
  interval is sidedb's to say. atm's side is task 5 below.
- **Still open, not filed:** an item's history merging close writes (0.4's question), and `Change` as JSON. Filing them
  is your call, as before.
