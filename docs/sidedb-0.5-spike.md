# Spike: sidedb 0.5 carries atm's data (ATM-1226)

[0.4's spike](sidedb-0.4-spike.md) (ATM-1206) found paged reads did what atm's lists need, and atm moved to 0.4
(ATM-1207). sidedb 0.5.0 came out on crates.io on 2026-12-24. Its main theme is unsettled clashes (its ADR-010): when two
replicas set one field apart and no rule settles it, every replica lists the clash until someone settles it. 0.5 also
tells a feed when syncing works again, searches one kind and searches lists. Those are the two requests atm filed in
sidedb's inbox (SDB-IN-11, clashes listed and settled; SDB-IN-12, recovery told), and the list search ATM-1166's answer
asked for. This spike runs 0.4's program on 0.5 and adds a section for what 0.5 adds. It opens a store 0.4 wrote, and
ports atm's own sidedb store to 0.5 in a throwaway worktree.

**Result: go. Adopt 0.5 now. atm's store needs no change, its tests one line, and ATM-1219 is no longer blocked.**
- **Everything that held in 0.4 holds,** section by section, with the same results and the same times (*What held*).
- **atm's store compiles on 0.5 unchanged.** atm reads no clash in its code, only in one test, which reads
  `Update::Clashes` now. atm-db's and atm-fs's 473 tests pass on 0.5.
- **Clashes are listed and settled as ADR-010 says.** The same clash, with the same ID, is listed on both clones in
  0.05 ms. It names its field, the value kept and each side's value and author. Settled on one clone with a value of the
  user's choosing, it is gone from the other's list after a sync. Settling it again is refused (`ClashChanged`), and
  nothing is written. A field atm's rules settle (the status) is never listed. That is all ATM-1219 waited for.
- **A followed feed is told of recovery.** On another handle, the dashboard's case, `SyncFailed` came 0.1 s after the
  failed sync, and `SyncRecovered` 0.37 s after the next sync that worked, once. That is SDB-IN-12. The app's sync line
  can hear both from its feed rather than wait for the next change.
- **Search by kind and in lists works.** `SearchQuery::kind("task")` keeps a page full of tasks: 50 of 50, where every
  kind's hits came before. It took half the time of a search of every kind. A label in a list, and a note's text through
  `search_entries("notes", "text")`, are found; a note's author is not, as asked.
- **A store 0.4 wrote opens in 0.5,** upgraded to store format 8 on the first open (1.42 s for 10,000 tasks, once).
  After that, 0.4 refuses it (`NewerStoreFormat { found: 8, supported: 7 }`). Replicas of 0.4 and 0.5 still sync,
  because the documents are unchanged.

- **sidedb:** `sidedb` 0.5.0 from crates.io (`=0.5.0`). Its dependencies are those of 0.4 (`loro` =1.21.1, `cel`
  =0.16.1, `rusqlite` 0.44), with the same Apache-2.0 license, and it needs Rust 1.99, as before.
- **Measured on Linux,** the same developer machine as 0.3 and 0.4, release build. Section 10 ran alone again, after a
  full run that shared the machine with a compile. Windows and macOS: not run (*What it didn't cover*).
- **The code:** [`spikes/sidedb-0.5/`](../spikes/sidedb-0.5/), 0.4's spike on 0.5's API, with section 21 (clashes,
  recovery, search by kind and in lists) and section 22 (a store 0.4 wrote). It is a workspace of its own that CI never
  builds. `cargo run --release --manifest-path spikes/sidedb-0.5/Cargo.toml -- <an empty folder>` runs it all again.
  What 0.5 changed comes from its changelog and docs.rs (read by web fetch, as before), and the compiler.

## What 0.5 changed

From its changelog and docs.rs:
- **Breaking:** a clash is a `Clash` (`id`, `item`, `field`, `kept`, and `sides`, two or more `ClashSide`s with each
  one's `value`, `revision`, `author` and `time`), no longer a `ConcurrentWrite` (`ours`, `theirs`).
  `SyncReport::concurrent_writes` is `SyncReport::clashes`: the clashes a sync brought that no rule settled, one listed
  already not repeated.
- **Breaking:** the feed's `Update::Clash { clash }` is `Update::Clashes { item, clashes }`: all of the item's unsettled
  clashes as they are now, sent after the item when they change, empty once the last is settled.
- **Breaking:** `Database` has a required method more, `clashes()` (only for an application implementing it itself).
- **Breaking, stored data:** store format 8. A file of an earlier format is upgraded when first opened. An earlier
  sidedb refuses it after that (`Error::NewerStoreFormat`). Documents are unchanged, so replicas of 0.4 and 0.5 sync.
- **Added:** `db.clashes().list(&ClashQuery)` (by kind, by item, paged) and `db.clashes().settle(&id, Some(value))`
  (or `None` to unset). `Error::ClashChanged` when another value came since, or it is settled already. A later write that
  changes the field's value settles it too. A clash survives the change log and trims.
- **Added:** `Update::SyncRecovered { time }`, sent once after a `SyncFailed` the same feed reported.
- **Added:** `SearchQuery::kind`, applied inside the search, so a page holds its limit of that kind.
- **Added:** a searched field may be a list, or a scalar holding one. `KindSchema::search_entries(field, key)` searches
  one key of a list of maps. A schema with `search_entries` can't be written by 0.4 (`UnreadableSchema`).
- **Changed:** a rule's choice is always written, also when the merge kept that value. A rule added later settles an
  older clash when a sync next pulls its item.
- **Fixed:** a followed feed says at once that its own sync failed, not at the next sync or change.

## What held

The same sections as 0.4's spike, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 21 ms, opened by name on the other clone before its first pull | yes |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once, now as a `Clash`; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 95 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.3 s later, its feed 5.1 s | yes |
| 6 | 10,000 tasks | yes, as 0.4 (*Measured*) |
| 7 | In an async server: 200 requests in 26 ms, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, 72 to 75 ms a write | as 0.4: the design never derives over neighbors |
| 16 | Aggregates: right, 0.5 ms a write, queryable, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.14 s, median 67 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: nothing lost apart or at once (200 notes from four processes in 0.47 s) | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as 0.4 |
| 14 | A link to a big item: 0.24 to 0.39 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right, one sprint's in 0.33 ms | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs: flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | yes (close writes still one revision: 101 at once, 51) |
| 21 | Clashes, recovery, search by kind and in lists | **new, yes** (below) |
| 22 | A store written by 0.4, opened by 0.5 | **new, yes** (below) |

## Measured

| | 0.3 | 0.4 | 0.5 |
|---|---|---|---|
| 10,000 tasks in one transaction | 1.29 to 1.45 s | 1.26 to 1.27 s | 1.28 s |
| 1,000 links, one write each | 0.42 to 0.48 s | 0.43 s | 0.43 s |
| Open the database again | 3.4 to 5.0 ms | 3.9 ms | 4.8 ms |
| Query `status = todo` (2,000), counted | 1.6 to 2.1 ms | 1.1 to 1.9 ms | 1.7 ms |
| Query `ready` (1,001) | 0.41 to 0.45 ms | 0.42 to 0.43 ms | 0.40 ms |
| Load those 2,000 tasks | 54 to 56 ms | 54 ms | 51 ms |
| Full-text search | 0.55 ms | 0.52 to 0.53 ms | 0.53 ms |
| One status change (§6) | 0.52 to 0.54 ms | 0.54 ms | 0.55 ms |
| 200 requests in the server (§7) | 28 to 29 ms | 25 ms | 26 ms |
| A status change, the sprint's counts as aggregates | 0.39 to 0.40 ms | 0.40 to 0.41 ms | 0.51 ms |
| A status change at 10,000 tasks, sync scheduled (§18) | 0.24 to 0.29 ms | 0.24 ms | 0.25 ms |
| A read of one item at 10,000 (§18) | 0.05 to 0.06 ms | 0.05 ms | 0.05 ms |
| The first page of 50 of 5,000, loaded (§19) | | 1.9 ms | 1.9 ms |
| The 20 last updated, by the index (§19) | | 0.50 to 0.52 ms | 0.57 ms |

**Section 21, what 0.5 adds:**

*Clashes.* Two clones set a task's `name` and its `status` apart:
- b's sync reports one clash, the name's: kept "b's name", its sides "a's name" by Ada and "b's name" by Bo. a's next
  sync reports it too (it is new to a). b's feed after its sync: the item, then `Clashes` with one.
- Both clones list it, with the same ID, in 0.05 ms; by item 1, by kind task 1, by kind sprint 0. The status is settled
  by atm's rule on both ("done") and never listed.
- Settled on a with "the name agreed": a's feed has the item, then `Clashes` with none, and a lists none. After a sync
  of each, b has "the name agreed", lists none, and its feed has the item and `Clashes` with none. Settling the same
  clash on b again is `ClashChanged`, and nothing is written.
- A new clash: a write of the kept value leaves it listed; a write that changes the value settles it, on both clones.
- Two tasks keyed ATM-2 made apart are two items, not a clash: none is listed, and atm renumbers them as before
  (section 3).

*Recovery told.* With a's remote gone, `sync` fails with git's message, and `status()` holds the failure, `failures: 1`
and `pending_writes: true`. A read of the feed then has `SyncFailed`. With the remote back, a sync works:
- **a followed feed on another handle** (the dashboard's, the app's) has `SyncFailed` 0.1 s after the failed sync and
  `SyncRecovered` 0.37 s after the one that worked, once;
- **a feed read afresh afterwards** has no `SyncRecovered`: recovery is told to a feed that told the failure. A reader
  that starts after the recovery reads it from `status()` (the last success later than the last failure), as atm's sync
  line does since ATM-1215.

*Search by kind and in lists,* 300 tasks and 300 inbox items all naming "parser":
| | |
|---|---|
| "parser", every kind | 600 hits, 11 to 14 ms |
| "parser", `kind("task")` | 300 hits, 6 to 7 ms; a page of 50 holds 50 tasks |
| A label in a list ("area7") | 1 |
| A note's text ("lexer"), `search_entries("notes", "text")` | 300 |
| A note's author ("claudette"), not its searched key | 0 |
| A phrase across two notes | 0 (a list is one text, but a phrase stays within an entry) |

**Section 22, a store 0.4 wrote** (0.4's spike's section 10: 10,003 tasks, 6 sprints), opened by 0.5:

| | |
|---|---|
| The first open, and a count | 1.42 s (upgraded to format 8, the indexes rebuilt) |
| Then a count and the 20 last updated | 1.7 ms |
| Opened again | 7.3 ms |
| Opened by 0.4 afterwards | refused: `NewerStoreFormat { found: 8, supported: 7 }` |

## What it changes in atm

**What it breaks:** nothing in atm's store, and one test. atm's code reads no clash: its store renumbers key clashes
itself and leaves the status and worker to the schema's rules. Only `clashes()` in atm-db's sidedb tests matched
`Update::Clash`. It reads `Update::Clashes` and their fields now. A clone opened by 0.5 can't go back to 0.4. That is
fine for atm, which pins one sidedb version for every machine of a user, but a release on 0.5 has to say so.

**What it fixes, or lets atm build without code of its own:**
1. **Conflicts a person resolves (ATM-1219)** were waiting on SDB-IN-11, which 0.5 delivers whole:
   `Clashes::list`, by item or kind and paged, for the page to show; `Clashes::settle` with the value the person
   chooses; `Update::Clashes` on the feed, to keep the page current; `ClashChanged` when someone else settled it first.
2. **The sync line hears recovery (SDB-IN-12).** The app and the dashboard follow a feed already. `SyncFailed` and
   `SyncRecovered` on it move the sync line at once, rather than at the next change (ATM-1215 left it there).
3. **Search keeps tasks inside sidedb** (`SearchQuery::kind`): atm's search (ATM-1166) filters the kind itself today,
   so a page can hold fewer tasks than its limit. With `kind`, a page is full.
4. **Search finds labels and notes**, as ATM-1166's answer asked of sidedb: `search` on labels (a scalar holding a
   list) and `search_entries` on notes' text. The JSON store's matcher follows, so both stores keep one meaning. The
   schema change needs every replica on 0.5 first (`UnreadableSchema` on 0.4), which pinning `=0.5.0` gives.

**Derived calculations atm could leave to sidedb:** none new in 0.5. What 0.3 and 0.4 offered still holds: ready,
blocked and waiting derived per task, sprints' counts as aggregates, events for counts over time, the order by time. The
tally of ATM-1221 and the pages and counts of ATM-1223 can come from aggregates and counted queries. ATM-1223 already
says so. Clashes add one thing atm no longer keeps itself: which fields two people set apart, and their values.

**Unchanged from 0.4:** one feed per watcher, the project config's `atm.db.*` parameters read at the root and given to
the store, the resolve rules in the schema (the status order, the worker's earliest take of ATM-1085), keys renumbered
by atm after a merge, and close writes by one peer merged into one revision (ATM-1120 plans for it).

## What atm should adopt, as tasks

1. **atm on sidedb 0.5.0** (new, P1): the pin moved to `=0.5.0`, the one test line, the release notes saying a
   project's store can't go back to 0.4 once opened by 0.5. deny.toml is unchanged (the same dependencies). `cargo deny
   check` fails as on 0.4: loro's xxhash-rust and heapless 0.7. That is ATM-1089's.
2. **ATM-1219, conflicts a person resolves:** unblocked, on 1, with the API above.
3. **The sync line told by the feed** (new, P2, on 1): the app and the dashboard move the sync line on `SyncFailed` and
   `SyncRecovered`.
4. **Search in labels and notes, one kind at a time** (new, P2, on 1): `SearchQuery::kind`, labels searched and notes
   by `search_entries`, the JSON store's matcher the same, so `--search` and the dashboard keep one meaning.

## What it didn't cover

- **Windows and macOS:** not run, as before. Nothing in 0.5 is platform-specific.
- **A clash with three sides,** from three clones, and a clash on a deleted item (listed again once it is restored).
- **Clashes at scale:** an item with more than 2,000 changes written apart isn't listed (docs.rs), and 10,000 clashes
  weren't listed. A project's clashes are few, and the list pages.
- **A replica on 0.4 syncing with one on 0.5** (documents unchanged, so it should), and a `search_entries` schema
  pushed to a 0.4 replica (refused, by the changelog).
- As before: trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing.

## For sidedb

- **Nothing broken.** 0.5 does what its changelog and ADR-010 say, measured above. SDB-IN-11 and SDB-IN-12 are
  answered.
- **A note, not filed:** `SyncRecovered` reaches a feed that reported the failure, not one started afterwards. That is
  as documented, and `status()` covers a late reader, but an application has to read both.
- **Still open, not filed:** an item's history merging close writes (0.4's question), a handle that never syncs on its
  own, and `Change` as JSON. Filing them is your call, as before.
