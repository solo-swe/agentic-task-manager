# Spike: sidedb 0.9 carries atm's data (ATM-1405)

[0.8's spike](sidedb-0.8-spike.md) (ATM-1377) moved atm to 0.8 (ATM-1378). sidedb 0.9.0 came out on crates.io on
2026-12-29. It fixes what ATM-1402 found and filed as SDB-IN-25: **`Repository::status` no longer syncs.** On 0.8 it
pushed the writes a manual handle had left waiting, which made a command push even though atm syncs only when asked.
It also adds OR in queries (`Query::any_of`, its ADR-019).

This spike runs 0.8's program on 0.9 and adds a section for both. It opens a store 0.8 wrote, and runs atm's tests on
0.9 in a throwaway worktree.

**Result: go. Adopt 0.9 now. It is a version bump with no code change, and it makes syncing explicit, as ATM-1402
meant.**
- **Everything that held in 0.8 holds** (*What held*), with the same numbers.
- **atm builds on 0.9 unchanged.** The pin and sidedb's entry in the lock file are the whole diff. All 3,996 of the
  workspace's tests pass, the app aside, which needs the dashboard's packages and doesn't use sidedb. So do all 1,130
  of the CLI suite's.
- **A write stays in its clone until `atm sync` sends it.** `Repository::status` no longer moves the remote, and nor
  does dropping a manual handle. Only an explicit sync does. The CLI suite's `todo` test for it ("a write stays in its
  clone until atm sync sends it") passes on 0.9.
- **OR in queries gives the same items as atm's queries today,** at about their cost. No query atm asks needs it yet
  (*What it changes in atm*).
- **The store's format is unchanged both ways:** 0.9 opens a store 0.8 wrote, and 0.8 opens it again after.

- **sidedb:** `sidedb` 0.9.0 from crates.io (`=0.9.0`). Its dependencies are 0.8's (`loro` =1.21.1, `cel` =0.16.1,
  `rusqlite` 0.44, `postcard` 1.2 and with it `heapless` 0.7), with the same Apache-2.0 license. atm's lock file
  changes in sidedb's entry only.
- **Measured on Linux,** the same developer machine as before, release builds. Windows and macOS: not run.
- **The code:** [`spikes/sidedb-0.9/`](../spikes/sidedb-0.9/), 0.8's spike on 0.9 with section 26 (`src/new09.rs`). It
  is a workspace of its own that CI never builds. `cargo run --release --manifest-path spikes/sidedb-0.9/Cargo.toml --
  <an empty folder>` runs it all again, and `-- new <an empty folder>` section 26 alone. What 0.9 changed comes from its
  changelog and docs.rs (read by web fetch, as before), and from the compiler.

## What 0.9 changed

From its changelog and docs.rs:
- **Fixed: `Repository::status` no longer syncs.** It pushed the writes a `SyncControl::Manual` handle had left waiting,
  and synced a database that was due. Its doc now says "Nothing is synced, whatever is due or waits to be, and no
  remote is asked." An `InMemoryRepository`'s databases did the same, and are fixed too.
- **Added: OR in queries** (ADR-019). `Query::any_of(conditions)` matches an item that meets at least one of them, on
  one field or several. A `Condition` is `eq`, `is_in` or `empty`, as the `Query` methods of the same names. The
  query's other conditions are all still required, as is another `any_of`. An item that matches several is listed and
  counted once. No conditions match nothing, and a condition on a field that isn't indexed adds nothing. The command
  line gets `--any-of FIELD=A,B` on `sidedb item list`, `ids` and `count`.
- **Fixed:** `sidedb status` no longer says syncing fails whenever it has once failed. It compared the last failure's
  time with the last success's, so a clock set back could hide or keep a failure.
- **No breaking change,** and no store format change: the format went to 10 in 0.8.

## What held

The same sections as 0.8's spike, run on 0.9, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 18 ms, opened on the other clone before its first pull | yes, on the ref `refs/sidedb/db/atm` |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once as a `Clash`; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 94 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.3 s later, its feed 5.4 s | yes |
| 6 | 10,000 tasks: one import 1.1 s, a status change 0.6 ms, a push 42 ms | yes |
| 7 | In an async server: 200 requests, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, about 80 ms a write | as before: the design never derives over neighbors |
| 16 | Aggregates: right, about 1 ms a write, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 62 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: 200 notes from four processes in 0.21 s, none lost | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as before |
| 14 | A link to a big item: about 0.5 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs: about 0.25 to 0.3 ms, flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | yes |
| 21 | 0.5's clashes, recovery told, search by kind and in lists | yes |
| 22 | A store written by 0.8, opened by 0.9, and by 0.8 again | **yes, both ways** (below) |
| 23 | 0.6's orders by the task's own fields, lists by their elements, counts by value | yes |
| 24 | 0.7's cursor without a read, batch, a handle that syncs only when asked | yes: 8 µs, 1 push for 100 writes, no push of its own |
| 25 | 0.8's updates from a version, health checks | yes: conflicts refused, 0.21 ms an update, a check of 1,000 tasks in 0.12 s |
| 26 | A status that never syncs, OR in queries | **new, yes** (below) |

## Measured

**Section 26, what 0.9 adds**, run alone.

A clone with a remote. Three tasks were synced, then a task was written through a manual handle, as atm writes:

| Then | The remote's ref moved |
|---|---|
| The write itself | no |
| `Repository::status`, consumed (4 ms), and three more | no (0.8: yes, at the first) |
| The manual handle dropped | no |
| An explicit `sync_with(now)` | yes |

OR in queries, at 10,000 tasks, a sixth of them in no sprint. Each timing is the median of 50 runs:

| Query | Items | Time |
|---|---|---|
| To do, in S3 or S4 or in no sprint: one `any_of` | 1,667 | 1.59 ms |
| The same as two queries, merged | 1,667, the same | 1.12 ms |
| The same as atm asks it today: `is_in` with `Null` for none | 1,667, the same | 1.60 ms |
| Its count, one `any_of` | 1,667 | 1.53 ms |
| Two counts added | 1,667 | 0.99 ms |
| Its first page of 50 | 50 | 1.83 ms |
| P0 or in S1: two fields | 3,333, each once, as two queries merged | |
| Two `any_of` together | 1,667, both required | |
| An `any_of` of no conditions | 0 | |
| S1 or a value of a field the kind doesn't index (`labels`) | 1,667, S1's alone | |

**Section 22, a store 0.8 wrote** (0.8's spike's `push` section: 10,000 tasks):

| | 0.9 | 0.8 again, after 0.9 |
|---|---|---|
| The first open, and a count | 5.5 ms | 6.1 ms |
| Then a count and the 20 last updated | 1.6 ms | 1.2 ms |
| A status change | 1.2 ms | 0.7 ms |
| Opened again | 3.2 ms | 3.0 ms |

## What it changes in atm

**What it fixes:**
1. **Syncing is explicit, as ATM-1402 made it.** Since ATM-1402, no command syncs at its end. But while opening a
   store, atm calls `Repository::status` to tell a fresh clone (one keeping no database yet, which takes in its
   remote's first), and on 0.8 that call pushed what the last command had written. With 0.9 it pushes nothing, so a
   write stays local until `atm sync`, or until `atm service` syncs while it runs.
   - The CLI suite's `todo` test passes on 0.9. It loses its `todo`, and becomes the check that keeps it so.
   - `docs/security-architecture.md` names the 0.8 push (*Sync on sidedb*, *Release 0.53.0*). That sentence goes.

**What it breaks:** nothing. The pin and the lock file are the whole diff.

**What it lets atm do, but atm doesn't need yet:**
1. **OR in one query.** atm's sidedb store already asks "one of these values, or none" (`FieldTest::OneOfOrEmpty`, a
   sprint with the backlog) as `is_in` with `Null`. That gives the same items as `any_of([is_in, empty])`, at the same
   cost (1.60 against 1.59 ms), so changing it buys nothing. atm's filters combine with AND, so nothing atm asks needs
   OR across two fields. If one comes, a filter of "this field, or that one", `any_of` asks it in one query, each item
   once.
2. **`any_of` costs more than two queries merged:** about 1.4 times as long for the IDs, and 1.5 times for a count, at
   10,000 tasks. It is still under 2 ms. For sidedb to look at, not for atm (below).

**What stays atm's own:** everything 0.8's report listed. 0.9 adds no check atm could hand over.

## What atm should adopt, as tasks

1. **atm on sidedb 0.9.0** (new, P1): the pin, sidedb's entry in the lock file, the `todo` dropped from
   `sync.test.mjs`, the 0.8 push taken out of `docs/security-architecture.md`, and a changelog line (a write now
   stays in its clone until `atm sync`, with no push in between). deny.toml is unchanged, as the dependencies are the
   same. Small enough to ship in 0.53.0 if it lands before that release, which would make 0.53.0's "syncing is
   explicit" hold as written.

No task for `any_of`: atm has no query that needs it.

## What it didn't cover

- **Windows and macOS:** not run, as before. 0.9 changes no transport code, so CI's run on the port is enough.
- **The app's tests on the port:** the app doesn't use sidedb. They run with the port, in its CI run.
- **A replica on 0.8 beside one on 0.9:** the format and the sync are unchanged, and the store opened both ways, so
  syncing between them wasn't run.
- **`Repository::sync`** (due databases only): atm doesn't call it.
- **The `sidedb status` fix:** atm reads a database's status through the library, whose record was right; the fix is
  in sidedb's command line.

## For sidedb

- **Nothing broken.** 0.9 does what its changelog says, measured above. SDB-IN-25 is fixed.
- **A note, not filed:** `any_of` costs about 1.4 to 1.5 times what the same OR costs as two queries merged in the
  application (IDs: 1.59 against 1.12 ms; counts: 1.53 against 0.99 ms; 10,000 items, three conditions on one indexed
  field). It isn't slow, and atm doesn't use it, so it is a remark for sidedb's own benchmarks, not a request.
