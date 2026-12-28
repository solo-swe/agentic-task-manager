# Spike: sidedb 0.8 carries atm's data (ATM-1377)

[0.7's spike](sidedb-0.7-spike.md) (ATM-1271) moved atm to 0.7 (ATM-1272). sidedb 0.8.0 came out on crates.io on
2026-12-28. It delivers what ATM-1376 waits for: **an update names the item version it was made from**, and two
writes that give one field different values are refused, with nothing written (its ADR-016). It also adds health
checks (ADR-017), a sync that falls back to a branch when a remote refuses sidedb's ref (ADR-018), and a store file
format that older sidedb can't open.

This spike runs 0.7's program on 0.8 and adds a section for updates from a version and health checks. It opens a store
0.7 wrote, and ports atm's stores to 0.8 in a throwaway worktree, where their tests run.

**Result: go. Adopt 0.8 now. The port is larger than 0.7's, but it is mechanical, and it gives ATM-1376 what it
needs.**
- **Everything that held in 0.7 holds** (*What held*).
- **atm doesn't compile on 0.8 unchanged.** `Database` is now a type, not a trait. Every `&impl Database`, `D:
  Database` and `R::Database` names the type instead, and atm's DAOs lose their type parameter.
- **An update must name the version its item was read at.** atm writes through import lines, and an update line now
  needs `read_at`. atm's held items keep the version each was read at, and its write plans name it. The links written
  after an import read their items' versions first. That is 26 files and about 350 lines, tests included. atm-fs's,
  atm-db's and atm-review's 1,045 tests then pass, one changed for the branch fallback.
- **A late write to a field someone else changed is refused, with nothing written:** on one clone, and after the other
  write came by sync. Writes to other fields, list pushes, a value the field already has, and a field a schema rule
  settles (atm's status) still merge. An import with one stale line writes none of its lines.
- **A version is cheap to hold and to name:** text such as `1886238206810627301:62`, read back the same. An update
  from a held version costs what one from a version just read costs (0.19 against 0.21 ms at 5,000 tasks).
- **A store 0.7 wrote opens in 0.8 at once (5.5 ms for 10,003 tasks), but 0.7 can't open it after:**
  `NewerStoreFormat { found: 10, supported: 8 }`. The format change is one way, unlike 0.6 to 0.7. Syncing between
  0.7 and 0.8 replicas still works.
- **A health check of 1,000 tasks takes 0.1 s,** reads only, and names 7 checks.

- **sidedb:** `sidedb` 0.8.0 from crates.io (`=0.8.0`). Its dependencies are 0.7's (`loro` =1.21.1, `cel` =0.16.1,
  `rusqlite` 0.44), with the same Apache-2.0 license. atm's lock file changes in sidedb's entry only.
- **Measured on Linux,** the same developer machine as before, release builds. Windows and macOS: not run.
- **The code:** [`spikes/sidedb-0.8/`](../spikes/sidedb-0.8/), 0.7's spike on 0.8's API (`Database` named as the
  type, updates from the version just read, import lines with `read_at`), and section 25 (`src/new08.rs`). It is a
  workspace of its own that CI never builds. `cargo run --release --manifest-path spikes/sidedb-0.8/Cargo.toml --
  <an empty folder>` runs it all again, and `-- new <an empty folder>` section 25 alone. What 0.8 changed comes from
  its changelog, README and docs.rs (read by web fetch, as before), and from the compiler.

## What 0.8 changed

From its changelog, README and docs.rs:
- **Breaking: `Database`, `Items`, `Clashes`, `Schema` and `Events` are types, not traits** (ADR-014), with the same
  methods. `LoroSqliteDatabase`, `impl Database` and `R::Database` are all `Database`. Applications can't implement
  them; `InMemoryRepository` is for tests.
- **Breaking: an update names the version it was made from** (ADR-016). `items.update(id, item.version(), &change)`
  returns the version it wrote. An import's update line needs `"read_at"`, and one without is refused as malformed.
  A late update is merged with what came since. It is refused only when two writes give one field different values,
  with `Error::Conflict { item, clashes }`, and nothing is written. A version the item never had is
  `Error::UnknownVersion`. `ItemVersion` is text (`Display`, `FromStr`), "for a page's form"; what the text says is
  sidedb's own. The README: "there are no locks".
- **Breaking:** errors carry no rusqlite or loro types: `Error::Storage` replaces `Sqlite`, `Loro` and `LoroExport`,
  and `NewerLoro` is `NewerDocumentFormat`. `From<Scalar> for loro::LoroValue` is gone. A `Repository` implemented
  by an application needs `check` and `check_all`.
- **Added: health checks** (ADR-017): `Repository::check(name)` and `check_all()` give a `HealthReport` (`findings`,
  each an error or a warning, `checks`, `is_sound()`), and `sidedb doctor`. Errors: a damaged file, an unreadable
  document, an index that doesn't match, data from a later sidedb. Warnings: dangling links, a failing sync, clashes
  to settle. Nothing is opened, changed or synced.
- **Added: a branch fallback** (ADR-018). When a remote refuses sidedb's ref, sync uses the branch
  `sidedb/db/<name>`. `git config sidedb.<name>.place branch` picks it from the start. A 0.7 clone doesn't see the
  branch, nor any write on it, though its own pushes to the ref are merged in.
- **Added:** `SyncFailure::kind` and `TransportError::failure_kind`: `Unreachable`, `Refused` or `Other`.
- **Changed: the store file format goes to 10 on open,** and an older sidedb refuses it. Sync is unchanged.
- **Fixed:** a handle no longer repeats a sync another handle has under way. A connection silent for a minute fails
  as `Unreachable`. `Items::revert` works on items with trimmed history.

## What held

The same sections as 0.7's spike, run on 0.8 with updates from the version just read, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 20 ms, opened on the other clone before its first pull | yes, still on the ref `refs/sidedb/db/atm` where the remote takes it |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once as a `Clash`; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 95 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.3 s later, its feed 5.1 s | yes |
| 6 | 10,000 tasks: one import 1.1 s, a status change 0.6 ms, a push 45 ms | yes |
| 7 | In an async server: 200 requests, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, about 80 ms a write | as before: the design never derives over neighbors |
| 16 | Aggregates: right, 0.4 ms a write, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 64 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: 200 notes from four processes in 0.29 s, none lost | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as before |
| 14 | A link to a big item: 0.21 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs: about 0.2 ms, flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | yes |
| 21 | 0.5's clashes, recovery told, search by kind and in lists | yes; a gone remote's failure now reads `kind: Unreachable` |
| 22 | A store written by 0.7, opened by 0.8, and by 0.7 again | **0.8 opens it; 0.7 can't after** (below) |
| 23 | 0.6's orders by the task's own fields, lists by their elements, counts by value | yes, each page the same as atm's sort |
| 24 | 0.7's cursor without a read, batch, a handle that syncs only when asked | yes: 6.5 µs, 1 push for 100 writes, no push of its own |
| 25 | Updates from a version, health checks | **new, yes** (below) |

## Measured

**Section 25, what 0.8 adds**, run alone. One clone, an item read at v1, then updated from v1 to v2:

| A late update, from v1 | Result |
|---|---|
| Another field (`name`) | written |
| `name` again, to another value (no rule settles `name`) | refused: `Conflict`, one clash on `name`, both sides with their authors; nothing written, the version unchanged |
| `name` to the value it has | written |
| `status` to another value (atm's resolve rule settles `status`) | written, the rule's value kept |
| A note pushed to a list | written |
| A version never written (`1:1`), or one from another database | refused: `UnknownVersion` |
| A malformed version text | refused when parsed |

| Two clones | Result |
|---|---|
| The same item read on both | the same version |
| b renames it and syncs. a, from what it read before its pull, renames it too | refused on a: `Conflict`, b's name kept |
| Both rename it apart, then sync | merged, one value kept on both, one clash listed (as in 0.7) |

| Imports | Result |
|---|---|
| Two update lines, the first stale on `name` | refused: `Conflict`; the second line not written either |
| An update line without `read_at` | refused: "an update names the version of the item it was made from" |

| An update at 5,000 tasks | |
|---|---|
| From a version already held | 0.19 ms |
| Read, then update from what was read | 0.21 ms |

| Health checks | |
|---|---|
| A sound database of 1,000 tasks | sound, 0 findings, 7 checks (file, schema, documents, index, links, sync, clashes), 0.1 s |
| `check_all` | one report per database |
| A database the clone hasn't | an error naming it |

**Section 22, a store 0.7 wrote** (0.7's spike's section 10: 10,003 tasks, 6 sprints), opened by 0.8:

| | |
|---|---|
| The first open, and a count | 5.5 ms (nothing rebuilt) |
| Then a count and the 20 last updated | 0.8 ms |
| A status change | 80 ms: this store's sprints derive their counts over their 2,000 neighbors (section 10's schema, 70 ms on 0.7, 80 on 0.8), which atm's design never does; without that rule a change costs 0.2 ms (section 18) |
| Opened again | 5.6 ms |
| Opened by 0.7 after 0.8 opened it | **refused:** `NewerStoreFormat { found: 10, supported: 8 }` |

## What it changes in atm

**What it breaks:**
1. **The build: `Database` is a type.** `&impl Database` is `&Database` in atm-db (`sidedb.rs`, `changes.rs`,
   `doctor.rs`, `lazy.rs`, `page.rs`, `schema.rs`, `updates.rs`), atm-fs (`sidedb.rs`, `feed.rs`, `lines.rs`) and
   atm-review (`store.rs`). `SidedbTaskDao`, `SidedbProjectDao` and `SidedbEntryDao` lose their `D: Database`
   parameter, and `SidedbStore<R: Repository<Database: Send + 'static>>` is `SidedbStore<R: Repository>`, as is the
   review store. The `Items as _`, `Clashes as _`, `Events as _` and `Schema as _` imports go.
2. **The build: update lines name a version.** atm-fs's `LineTarget::Update(ItemId)` is
   `LineTarget::Update(ItemId, ItemVersion)`, written as `{"update": …, "read_at": …}`. The versions come from where
   atm read the items:
   - atm-db's `ProjectItems` keeps each item's version beside it (`put(id, version, item)`), from every place it is
     filled (the snapshot's feed, `lazy.rs`, `updates.rs`). Its write plan names it on every update and deletion.
   - The later links, written once an import has created their items, come from `write_links`. It reads the linking
     items' versions (one `show`), then writes the lines (`link_sources`, then `link_lines` with the versions).
   - atm-review's snapshot keeps each item's version, and `HeldReview` carries its items' versions into its plan.
3. **A behavior: a write that races another on one field is refused.** atm reads the items it changes just before it
   writes them, so the window is small. When another process changes the same field to another value in that
   window, sidedb now refuses the whole import. atm says so as any store failure: "the sidedb store: …". Before, the
   two writes merged and a clash was listed. ATM-1376 turns this into atm's own refusal.
4. **A behavior: a remote that refuses sidedb's ref no longer refuses the data.** The sync goes to the branch
   `sidedb/db/atm`, so atm's refusal advice ("move it to the task files … `atm db convert --to json-git`") is now
   shown only when the remote refuses that branch too. atm-db's refusal test gets a remote that refuses the branch as
   well, and a new test checks that a remote refusing only refs holds the data on the branch.
5. **The store's format, one way.** Once an atm on 0.8 opens a project's store, an atm on 0.7 can't open it on that
   machine (an error naming the newer format). **This repository keeps its own tasks on sidedb,** so the first atm
   on 0.8 that runs here must be the installed one: install it as soon as ATM-1378 is in, on every machine that works
   here (the Windows VM too). Other clones keep syncing with it.

The port is in the worktree's diff (26 files, +355 −202). Run there, atm-fs's, atm-db's and atm-review's 1,045 tests
pass. Clippy, the rest of the workspace and the CLI suite run with ATM-1378.

**What it fixes, or lets atm build without code of its own:**
1. **ATM-1376, conflict refusals through sidedb.** atm's DAOs compare each change's `before` with what they hold, then
   write, and two writers can both pass that check. With 0.8 the write itself is refused when a field moved, so the
   check and the write are one step. What ATM-1376 adds on top:
   - `Error::Conflict` from sidedb becomes atm's `Conflict`, saying the task changed since it was read and to read it
     again, as `changed_since` says now;
   - the version can travel with what a reader saw. The dashboard reads a task, a person edits it, and the save
     names the version read with the page; `ItemVersion`'s text is meant for that. A late save to another field then
     merges, and only a save over a field someone else changed is refused. Whether atm wants that, beyond the
     command's own read-then-write, is ATM-1376's design question.
2. **`atm doctor` can report the store's health.** `Repository::check` finds a damaged file, an unreadable document,
   an index that doesn't match, dangling links, a failing sync and clashes to settle, for the task database and the
   reviews'. atm's sidedb doctor (`doctor.rs`) reports only the database's status today.
3. **A sync failure's kind comes from sidedb.** atm reads "[remote rejected]" in the failure's text to tell a refusal
   (`refusal.rs`). `SyncFailure::kind` gives `Refused`, `Unreachable` or `Other`. The sync line can say a remote is
   unreachable (offline) apart from failing.
4. **Two of ATM-1279's suspects are fixed in sidedb:** a handle repeating a sync another has under way, and a silent
   connection hanging a sync. The Windows feed test (no recovery notice within 20 s) may pass because of them. That
   needs a CI run on 0.8 to tell.

**What stays atm's own:** the change sets' `before` checks for what sidedb doesn't see (a task removed, a key
renumbered, settings that derive task fields), and the snapshot (ATM-1343 shrinks it).

## What atm should adopt, as tasks

1. **ATM-1378, atm on sidedb 0.8.0** (exists, P1): the pin, sidedb's entry in the lock file, and the port above.
   CHANGELOG: the store's format moves one way, a racing write to one field is refused, and a remote that refuses
   sidedb's ref holds the data on a branch. deny.toml is unchanged (the same dependencies).
2. **ATM-1376, conflict refusals through sidedb's optimistic locking** (exists, on 1): sidedb's `Conflict` as atm's,
   and the version carried with what a reader saw, as its design decides.
3. **atm doctor reports sidedb's health check** (new, P2, on 1): `Repository::check` for the task and review
   databases, its errors as doctor's errors and its warnings as warnings.
4. **The sync line reads sidedb's failure kind** (new, P3, on 1): `SyncFailure::kind` in place of the "[remote
   rejected]" match, with `Unreachable` told apart.

## What it didn't cover

- **Windows and macOS:** not run, as before. The branch fallback and the one-minute timeout touch git transport, so
  CI's run on ATM-1378 is the first on them.
- **atm's full suites on the port:** the store crates' 1,045 tests ran. The CLI suite, clippy and the e2e run with
  ATM-1378.
- **`git config sidedb.<name>.place branch`,** and a 0.7 clone beside a 0.8 one on a remote that refuses refs: the
  0.7 clone sees none of the branch's writes. Every atm on such a project needs 0.8.
- **A health check of a damaged store:** only a sound one was checked.
- **Trimmed history and `revert`:** atm uses neither.

## For sidedb

- **Nothing broken.** 0.8 does what its changelog says, measured above.
- **A note, not filed:** a version from another item of the same import (same peer, a counter inside the item's
  range) was taken as this item's in a first run, where a version from another database was `UnknownVersion`.
  Whether a version should be checked as the item's own is sidedb's to say. atm only names versions of the item it
  read, so it doesn't meet it.
