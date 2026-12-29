# Spike: sidedb 0.6 carries atm's data (ATM-1248)

[0.5's spike](sidedb-0.5-spike.md) (ATM-1226) moved atm to 0.5 (ATM-1227). sidedb 0.6.0 came out on crates.io on
2026-12-24. Its theme is query indexes (its ADR-011, *Indexes the schema declares, list elements, and counts by
value*). Those are the two requests atm filed for ATM-1223, the dashboard's pages and counts read from sidedb rather
than from every task in memory: SDB-IN-14, a query ordered by an indexed or derived field, and SDB-IN-15, a list
field's elements indexed for exact filters, with IDs and a count. This spike runs 0.5's program on 0.6 and adds a section
that puts atm's own list and board queries through what 0.6 adds. It opens a store 0.5 wrote, and ports atm's stores to
0.6 in a throwaway worktree.

**Result: go. Adopt 0.6 now. atm's code needs no change, and ATM-1223 is no longer blocked.**
- **Everything that held in 0.5 holds,** section by section, most of it faster (*What held*, *Measured*).
- **atm compiles on 0.6 unchanged.** atm-db's, atm-fs's and atm-review's 932 tests pass, with no line changed. None of
  0.6's breaking changes touches atm: it filters on no null, copies no `Order`, and implements no `Items` of its own.
- **atm's board column and List come from sidedb, a page at a time, in atm's order.** The To Do column (ready first,
  then by priority, then by number) over 10,000 tasks: the first page of 50 in 1.7 ms, every page of 5,000 in 1.2 ms a
  page, and its count in 0.33 ms. Each page is in exactly the order atm's in-memory sort gives. A dependency marked done
  moves the task that waited on it among the ready ones at once.
- **Labels and components are found by their elements,** written as atm writes them (a scalar holding a list). One
  label, two labels, either of two, and no label: each count is right, and the empty filter takes 0.1 ms.
- **The filters' tallies are counted by value in one call** (`Items::count_by`): every label's count in 0.5 ms, the
  status kinds' and priorities' in 0.35 to 0.4 ms, a sprint's labels in 1.6 ms.
- **The indexes can be added to an existing database by a lens:** 0.9 s for 10,000 tasks, once. Before the lens the
  same ordered page is right too, sorted without an index, in 3.2 ms.
- **A store 0.5 wrote opens in 0.6,** its index rebuilt once on the first open (1.3 s for 10,000 tasks). 0.5 can still
  open it afterwards, rebuilding its own index, until a schema with `index_by` is set.

- **sidedb:** `sidedb` 0.6.0 from crates.io (`=0.6.0`). Its dependencies are those of 0.5 (`loro` =1.21.1, `cel`
  =0.16.1, `rusqlite` 0.44), with the same Apache-2.0 license, and it needs Rust 1.99, as before.
- **Measured on Linux,** the same developer machine as 0.3 to 0.5, release build, alone on the machine. Windows and
  macOS: not run (*What it didn't cover*).
- **The code:** [`spikes/sidedb-0.6/`](../spikes/sidedb-0.6/), 0.5's spike on 0.6's API, unchanged but for section 23
  (`src/new06.rs`) and section 22's title. It is a workspace of its own that CI never builds.
  `cargo run --release --manifest-path spikes/sidedb-0.6/Cargo.toml -- <an empty folder>` runs it all again. What 0.6
  changed comes from its changelog, its ADR-011 and docs.rs (read by web fetch, as before), and the compiler.

## What 0.6 changed

From its changelog, ADR-011 and docs.rs:
- **Breaking:** `Query::eq` with null, and `is_in` with null among its values, also find items where the field was
  never set; before, only a written null matched.
- **Breaking:** a filter on an indexed scalar field also finds items whose value is a list holding the value asked for.
- **Breaking:** `Order` is no longer `Copy`.
- **Breaking:** `Items` has one more required method, `count_by` (only for an application implementing it itself).
- **Breaking:** a schema change giving a kind more than 500 indexed and derived fields is refused
  (`SchemaChangeRefused`).
- **Added: orders by an item's own fields.** `Order::by([SortKey::descending("ready"), "rank".into()])`, by indexed
  and derived fields (a scalar, a counter, a derived field or an aggregate) of the query's kind. Ties go by ID; an item
  with nothing to go by comes after the others either way. Refused (`InvalidArgument`): no keys, a key twice, a field not
  indexed or derived, a query without a kind.
- **Added: `KindSchema::index_by(keys)`** declares an index for such an order (at most 8 keys, 32 such indexes a kind),
  and `Lens::index_by(kind, keys)` / `unindex_by` add or remove one in a later version. Without one, the order is the
  same, but every page sorts all matches.
- **Added: lists indexed by their elements.** `index` on a list field, or on a scalar holding a list, indexes each of
  its strings, numbers and booleans: `Query::eq("labels", "ui")` and `is_in` match an element. `Query::empty(field)`
  finds no value, null or an empty list.
- **Added: counts by value.** `Items::count_by(&CountQuery::new(query, field)) -> Page<ValueCount>`, each
  `ValueCount { value: Option<Scalar>, count: u64 }`, `None` last for the items with nothing in the field; an item counts
  once for each different element of its list. `CountQuery::limit` and `after` page it.
- **Changed:** the index keeps a kind's indexed and derived fields in one row per item, rebuilt once on a database's
  first open. Documents are unchanged. Reads and writes of items written several times are faster.
- **Compatibility:** once a database's schema has `index_by`, an earlier sidedb reads it and doesn't write to it
  (`UnreadableSchema`): every replica is upgraded first.

## What held

The same sections as 0.5's spike, with the same results.

| § | What | Held |
|---|---|---|
| 1 | atm's kinds: ready, search, notes, a sprint's derived counts | yes |
| 2 | Sync through git: 7 items pushed in 18 ms, opened by name on the other clone before its first pull | yes |
| 3 | Writes made apart: the status settled by the resolve rule; `name` reported once as a `Clash`; a key clash renumbered | yes |
| 4 | The change feed: another process's write seen 96 ms after it returned | yes |
| 5 | History and revert: 9 revisions with their authors and fields; a revert restores the whole item | yes |
| 8 | A newer atm on one machine: refused before its sync, schema 2 and `due` after it | yes |
| 9 | Sync on a schedule: the other clone has the write 5.5 s later, its feed 5.4 s | yes |
| 6 | 10,000 tasks | yes, faster (*Measured*) |
| 7 | In an async server: 200 requests in 24 ms, the watch thread saw all 50 writes | yes |
| 10 | Sprint stats derived over neighbors: right, 79 to 82 ms a write | as 0.5: the design never derives over neighbors |
| 16 | Aggregates: right, 0.4 ms a write, queryable, the same on two clones | yes |
| 11 | 20 watchers: ready in 0.09 s, median 58 ms to see a write, almost no CPU | yes |
| 12 | Several agents on one task: nothing lost apart or at once (200 notes from four processes in 0.22 s) | yes |
| 13 | Counts kept as writes go: the counters drift on two clones and a repair fixes them; the local view stays right | as 0.5 |
| 14 | A link to a big item: 0.18 to 0.23 ms a status change, linked or not | yes |
| 15 | Counts derived as events, by group: right, one sprint's in 0.34 ms | yes |
| 17 | Database revisions: the log, a read at a revision, a revert | yes |
| 18 | What a write costs: flat in the database's size | yes |
| 19 | Paged reads, a list by time, a long history | yes (close writes merged more: 101 at once, 27 revisions) |
| 21 | 0.5's clashes, recovery told, search by kind and in lists | yes |
| 22 | A store written by 0.5, opened by 0.6 | **yes** (below) |
| 23 | Orders by the task's own fields, lists by their elements, counts by value | **new, yes** (below) |

## Measured

| | 0.4 | 0.5 | 0.6 |
|---|---|---|---|
| 10,000 tasks in one transaction | 1.26 to 1.27 s | 1.28 s | 0.99 s |
| 1,000 links, one write each | 0.43 s | 0.43 s | 0.35 s |
| Open the database again | 3.9 ms | 4.8 ms | 4.4 ms |
| Query `status = todo` (2,000), counted | 1.1 to 1.9 ms | 1.7 ms | 0.37 ms |
| Query `ready` (1,001) | 0.42 to 0.43 ms | 0.40 ms | 0.11 ms |
| Load those 2,000 tasks | 54 ms | 51 ms | 49 ms |
| Full-text search | 0.52 to 0.53 ms | 0.53 ms | 0.57 ms |
| One status change (§6) | 0.54 ms | 0.55 ms | 0.62 ms |
| 200 requests in the server (§7) | 25 ms | 26 ms | 24 ms |
| A status change, the sprint's counts as aggregates | 0.40 to 0.41 ms | 0.51 ms | 0.39 ms |
| A sprint's counts by status, by the task's indexed sprint (§10) | | 130 ms | 2.0 ms |
| A status change at 10,000 tasks, sync scheduled (§18) | 0.24 ms | 0.25 ms | 0.20 ms |
| A read of one item at 10,000 (§18) | 0.05 ms | 0.05 ms | 0.02 ms |
| The first page of 50 of 5,000, loaded (§19) | 1.9 ms | 1.9 ms | 1.6 ms |
| The 20 last updated, by the index (§19) | 0.50 to 0.52 ms | 0.57 ms | 0.42 ms |

**Section 23, what 0.6 adds,** on atm's task as 0.6 can index it: `status` held as `{id, kind}` as atm holds it, with its
kind derived (`kind`), the priority's rank derived (`rank`, P0 first, none as the default P2), `ready` derived by atm's
rule, labels and components each a scalar holding a list and indexed, and three indexes declared: ready first then rank
then number, rank then number, and the last started first. 10,000 tasks, half of them to do, a quarter of those waiting on
another task:

| | |
|---|---|
| The To Do column's first page of 50, ready first, by priority and number | 1.7 ms, the same 50 as atm's sort |
| Every page of it (100 pages, 5,000 tasks) | 1.2 ms a page, all in atm's order |
| Its count | 0.33 ms |
| A dependency done | written in 0.62 ms; the task that waited is ready, the column still in order |
| A page from the 2,500th, by reading 2,500 IDs to get its position | 2.3 to 2.6 ms, in order |
| Label `ui`, by priority: a page of 50 and its count (857) | 2.2 to 2.5 ms, both right |
| `ui` and `area11`; `area1` or `area2`; no label | 171, 344, 1,429 (0.1 ms): each right |
| Component `cli` (a scalar holding a list) | 3,334, right |
| `eq("sprint", null)`, the sprint never set | 910, right (0.6's new meaning) |
| `count_by` labels (52 values, 1,429 with none) | 0.5 ms |
| `count_by` the status kind (5) | 0.4 ms |
| `count_by` priority (5, 2,000 with none) | 0.35 ms |
| `count_by` labels of one sprint (27 values) | 1.6 ms |
| `count_by` components of the tasks to do | 2.7 ms |
| A status change, with the three indexes and three derived fields | 0.25 ms |

*The indexes added later,* on a database made without them (atm's today), the same 10,000 tasks:

| | |
|---|---|
| The To Do column's first page, no declared index | 3.2 ms, the same tasks |
| 2,550 IDs of it | 3.3 ms |
| The two indexes added by a lens (`Lens::index_by`) | 0.9 s, once |
| Then the first page; 2,550 IDs | 1.7 ms; 1.3 ms |

An order by `labels` is taken, not refused: the refusal of a list is by the field's type, and atm's labels are a scalar
holding a list. atm never orders by labels, so it doesn't matter, but the order such a query gives is unspecified.

**Section 22, a store 0.5 wrote** (0.5's spike's section 10: 10,003 tasks, 6 sprints), opened by 0.6:

| | |
|---|---|
| The first open, and a count | 1.32 s (the index rebuilt in one row per item) |
| Then a count and the 20 last updated | 1.9 ms |
| Opened again | 6.9 ms |
| Opened by 0.5 afterwards | taken: 1.55 s the first time (its own index rebuilt), then as before |

## What it changes in atm

**What it breaks:** nothing. atm's stores compile on 0.6 unchanged and their 932 tests pass. Its queries filter on
booleans, numbers and strings that are always set, so neither new meaning of `eq` changes an answer. A clone opened by
0.6 can still go back to 0.5, unlike 0.4 to 0.5, until atm sets a schema with `index_by`. From then on every replica
needs 0.6, which pinning one sidedb version for every machine of a user already gives.

**What it fixes, or lets atm build without code of its own:**
1. **ATM-1223, the dashboard's pages and counts read from sidedb,** waited on SDB-IN-14 and SDB-IN-15, which 0.6
   delivers. Each of atm's `TaskOrder`s maps to an `Order::by` over fields atm already writes, plus three derived:
   - `Key`: `number`;
   - `Priority`: `rank`, then `number`;
   - `ReadyFirst`: `ready` descending, then `rank`, then `number`;
   - `RecentlyStarted`, `RecentlyCompleted`, `RecentlyUpdated` and `RecentlyCreated`: atm's own timestamps,
     descending;
   - `Phase`: the phase, then `number`.

   The page's filters, labels and components included, become `eq`, `is_in` and `empty`. Its count comes from
   `Items::count`, and the page itself from `Items::list` with a limit. atm's page starts at a count (`start`), not at a
   position: reading the IDs before it gives the position, 2.5 ms at the 2,500th, so the route keeps its offset.
2. **The filters' tallies (ATM-1221) can come from `count_by`**, by status kind, priority, type, label and component,
   with the page's other filters, in a call each, rather than by reading every task.
3. **Faster plain queries.** atm's ready list (`Query::eq("ready", true)`), the counts by status and a sprint's
   counts by the task's indexed sprint are 3 to 65 times faster with no change in atm.

**What ATM-1223 has to decide:** a task's priority rank depends on the project's priority vocabulary, which a project
can reorder. A derived `rank` writes the vocabulary into its CEL, so a reordered vocabulary is a lens that derives it
again (`Lens::derive`), which rewrites the index once. A rank field atm writes beside each task, as it writes
`open_issues`, would be rewritten on every task instead. The derived field is the smaller change, and vocabularies are
rarely reordered.

**Derived calculations atm could leave to sidedb:** the page's order and cut, its count, and the tallies. They are
atm-lib's in memory today, for both stores. The JSON store keeps doing them in memory, and the Store trait's optional
page answer (ATM-1223's design) lets sidedb's store do them in its index.

**Unchanged from 0.5:** one feed per watcher, the project config's `atm.db.*` parameters read at the root, the resolve
rules in the schema, keys renumbered by atm after a merge, clashes listed and settled (ATM-1219). Close writes by one
peer are merged into one revision even more often (27 revisions for 101 writes at once, 51 in 0.5). A task's history
(ATM-1245) lists fewer revisions for a burst of writes. Its undo (ATM-1244) is atm's own list, so it doesn't depend on
this.

## What atm should adopt, as tasks

1. **atm on sidedb 0.6.0** (new, P1): the pin moved to `=0.6.0`. No code or test changes. The release notes say each
   project's store rebuilds its index once on the first open. deny.toml is unchanged (the same dependencies), and
   `cargo deny check` fails as on 0.5, on loro's xxhash-rust and heapless 0.7. That is ATM-1089's.
2. **ATM-1223, pages and counts read from sidedb:** unblocked, on 1, with the API above. Its schema's next version (a
   lens) derives the status kind and ID and the rank, indexes labels and components, and declares one index per
   `TaskOrder`.
3. **The filters' tallies counted by sidedb** (new, P2, on 2): the header's and the filters' counts (ATM-1221) from
   `count_by` on a project on sidedb.

## What it didn't cover

- **Windows and macOS:** not run, as before. Nothing in 0.6 is platform-specific.
- **Atm's real schema with the indexes,** with its 30-odd task fields and their lens on this repository's own
  database: ATM-1223 builds it. The spike's task has the fields the orders and filters need.
- **Orders by atm's timestamps** (`completed_at`, `updated_at`): only `started_at` was declared, which is the same case.
- **A replica on 0.5 syncing with one on 0.6** (documents unchanged, so it should), and a schema with `index_by` pushed
  to a 0.5 replica (refused, by the changelog).
- As before: trimming, `Lens::convert_field`, `InMemoryRepository`'s replicas syncing.

## For sidedb

- **Nothing broken.** 0.6 does what its changelog and ADR-011 say, measured above. SDB-IN-14 and SDB-IN-15 are
  answered.
- **A note, not filed:** an order by a scalar holding a list is taken (section 23), where a list field's is refused.
  ADR-011 lists lists among what an order refuses. Whether a scalar holding a list should be refused too is sidedb's to
  say.
- **Still open, not filed:** an item's history merging close writes (0.4's question; more merged now), a handle that
  never syncs on its own, and `Change` as JSON. Filing them is your call, as before.
