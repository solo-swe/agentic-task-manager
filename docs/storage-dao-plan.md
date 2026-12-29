# Storage through DAOs: no whole reads

## Why

Since this repository moved to sidedb (ATM-1073), the dashboard is slow: a refresh takes 5–10 s, and the Inbox tab
shows its first item after more than 10 s. Measured on this repository:

| Request | Time |
|---|---|
| `api/projects` | 1.1 s |
| the tasks route, even with `limit=0` | 2–3 s |
| the CLI's full read | 135 ms |

The store isn't slow; the way atm uses it is:

- **Whole reads.** `Store::record()` (now `project_record()`), `list_tasks()` and `read()` hand out every task, and
  sidedb's store builds them by replaying its whole feed (`ItemSnapshot::refresh`).
- **Everything worked out from everything.** atm-lib derives every view (a page of tasks, a project's card, the inbox)
  from all tasks, where one query would do.
- **Nothing kept between requests.** The service opens the project and reads it whole for each request.

A page of tasks should be one query on an indexed field: `populate(db.search(filter))`.

## The design

### `Dao<T>`: one kind of record, read and written on its own

```rust
pub trait Dao<T> {
    type Id;
    type Position;
    fn create(&mut self, record: &T) -> Result<T>;
    fn read(&self, id: &Self::Id) -> Result<Option<T>>;
    fn update(&mut self, record: &T) -> Result<T>;
    fn delete(&mut self, id: &Self::Id) -> Result<()>;
    fn list(&self, query: &Query, after: Option<&Self::Position>) -> Result<Page<T, Self::Position>>;
    fn count(&self, query: &Query) -> Result<ListCount>;
    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<T, Self::Id>>;
}
```

- `count` is how many records a query matches, its order and limit aside: sidedb counts through its index, the other
  stores count what `list` would find.
- `changes` is what happened to the DAO's records after a cursor (`Store::cursor`, where the store's data stands, read
  without reading it): each record kept as it is now (`Change::Kept`), removed (`Removed`), or `Reset` when the store
  can't say, and the cursor to ask from next. sidedb reads its change feed for the DAO's kind; the JSON and memory
  stores say `Reset` when their data moved. A `StoreView` turns a task gone to another collection into `Removed`.

- `create` and `update` return the record as stored: the store writes IDs and times.
- A record holds an optional ID, given by the store when it has none (a task), or by atm (a project's).
- `list` returns one page: its records and where the next one starts. The position is the store's own (sidedb's
  `Position`, a count for the stores filtered in memory), only good for the query it came from.
- One query type for every store, `record_query::Query`, on sidedb's model: `eq`, `one_of` and `empty` conditions,
  all of them met; an order of fields; a page size. A list field passes when one of its elements does.
- DAOs are bound statically, never `dyn Dao`: each store has its own (`SidedbTaskDao`, `JsonGitTaskDao`,
  `MemoryTaskDao`, …), and callers know only the trait.

### The records and their DAOs

| Record | Type | DAO |
|---|---|---|
| A task, working or archived | `Task` | the task DAO; archived tasks are a condition on its place, not a DAO of their own |
| The project and its whole vocabulary: statuses, types, priorities, labels, components | `Project` | the project DAO |
| A sprint | `Sprint` | the sprint DAO |
| A release | `Release` | the release DAO |

`Project` holds no tasks, sprints or releases. sidedb keeps statuses as items of their own: its project DAO reads and
writes them with the project item, as one record. A project isn't deleted through its own task data: the project
DAO's `delete` refuses.

### `TaskStore`: the known stores, statically

atm-lib holds a `TaskStore`, an enum of the stores atm has (`JsonGit`, `Sidedb`, `Memory`), in place of
`Box<dyn Store>`. It hands out each store's DAOs through one generic enum, `StoreVariant<J, S, M>`, which implements
`Dao<T>` by passing each call to its arm, and is also the position (a position from another arm is refused).
`crates/atm-db/src/task_store.rs` is the one file outside sidedb's module that names it, the one entry in the
`sidedb-stays-in-its-module` rule's ignores.

The store registry's factories return a `TaskStore`. The plain `MemoryStore` is only the data behind the shared memory
store, whose opening is the `Memory` arm.

### `StoreView`: one collection, nothing else

A `StoreView` is a store and a collection (ADR-020), and nothing more: nothing cached, everything passed through, and
its task DAO's `list` adds the condition on the collection.

### The `Store` trait, at the end

A few methods (sync, subscribe, stamp, doctor, …) and the DAO methods. `Store::doctor()` reports what is wrong with the
storage itself (a malformed file and where, a sync failing); atm's doctor runs its own checks on top of it.

## Where it stands

Done and pushed: tasks 1 to 14, task 11's refusals on sidedb's optimistic locking too (ATM-1376, on sidedb 0.8,
ATM-1378). `atm doctor`, `atm db archive` and
`atm db convert` read their settings through the project, sprint and release DAOs and their tasks, archived ones too,
page by page.

- The `Dao` trait and `record_query`; the task, project, sprint and release DAOs of the three stores, archived tasks a
  condition of the task DAO; `TaskStore` and `StoreVariant`; `StoreView` as above; `Store::doctor()` in place of
  `raw()`; `ProjectInfo` renamed `Project`.
- atm-lib's `Project` owns the `TaskStore`; `project.data()` gives the collection's `CollectionData`, which reads
  through the DAOs (task 5). With it went most of tasks 10, 11 and 14: every caller of the deleted whole reads moved.
  Whole reads left on purpose: status, summary, the projects list's cards, releases and the foreign snapshot.
- The JSON store's DAOs work on its files (`jsongit::TaskFiles`), never on `JsonGitStore`, as sidedb's work on the
  `Database`; the memory store's on its shared data.
- The service keeps one sidedb database per project, and starts its server with glibc's allocator held to two arenas
  (ATM-1327's fix: its pool kept every database it opened, and grew to 20 GB).
- The tasks route reads only the reviews its page names (`ReviewStore::statuses`), and the review store's revision is
  its database's cursor, with no feed read (task 7).
- A project's card (task 8): its counts from `Dao::count`; its board, next tasks, what needs the user and its agents
  from its unfinished tasks and the tasks they depend on; the few finished tasks its done columns show read by ID; its
  history (last done, completions, stats, the Progress tab, the sprints' and releases' numbers) from a
  `ProjectHistory` the service keeps per project: what the card needs of each finished or archived task, read once,
  then kept up to date by the task DAO's `changes` (read again on `Reset`, or when the settings, sprints or releases
  change).

## Measured

Before the fix (ATM-1336, 2026-12-26), the installed atm 0.52.0 service on this repository (on sidedb, 1,344
tasks), each request twice, the same both times:

| Request | Answer | Time |
|---|---|---|
| `api/projects` (every registered project) | 242 KB | 1.12–1.15 s |
| the tasks route, `limit=0` | 114 KB | 2.04 s |
| the tasks route, a page of 50 | 356 KB | 2.29 s |
| the inbox's page (`collection=inbox`, 50) | 211 KB | 2.13 s |
| the inbox's tally | 3 KB | 2.14 s |
| an inbox item's details (`tasks/ATM-IN-37?collection=inbox`) | 1 KB | 2.18 s |
| the inbox's *Asked of you* (`inbox/asked`) | 2 KB | 1.01 s |

What it says:

- **About 2 s is a project's opening, whatever is asked.** A 1 KB item and a 3 KB tally take as long as a page of 50;
  a page's 50 tasks add 0.25 s. That is the whole read on opening (task 7's target first), not the page's own work.
- **`limit=0` still answers 114 KB:** the project and what is worked out from every task come with an empty page.
- **The Inbox tab is several of these one after another:** its page, tally and first item at about 2.1 s each, with
  *Asked of you* and the projects list, about 8.5 s before its first item shows: the "10+ s" seen.

After task 7 (2026-12-26), the tasks route on a server of this build with its own copy of the state folder, nothing
else asking it, `ATM_TIMINGS` on (through cargo's `--config "env.ATM_TIMINGS='1'"`):

| Request | Before task 7 | After |
|---|---|---|
| the tasks route, `limit=0` (on the installed service) | 114 KB, 2.04 s | 6 KB, 0.92 s |
| the tasks route, a page of 50 | 355 ms | 90 ms |

Before it, the reviews were most of a page: the review store replayed its whole feed twice a request (about 105 ms
each), once for the `ETag`'s revision and once for the page's review statuses. After it, a page of 50 is: the reviews
it names, 8 ms; its tasks, 35 ms; where their commits are, 14 ms; their views, 9 ms.

After task 8 (2026-12-26), `api/projects` on the same kind of server (every registered project, this repository's
history read on the first request):

| Request | Before task 8 | After |
|---|---|---|
| `api/projects`, nothing cached | 1.6 s | 0.57 s |
| `api/projects`, cached | 38 ms | 30 ms |

Of the 0.57 s, the waiting code reviews' feed read is 110 ms (`review_pages::waiting_reviews`); a card after a change
reads only the task DAO's changes, not the history again.

After task 9 (ATM-1339, 2026-12-26): the inbox's pages come from the store's page like the tasks', whatever the
project's sprints; its tally from its own task digest; and the tasks made from a page's items from one query on their
`from` (`inbox::made_for_items`), not every task. On a server of this build, warm (the browser, before, beside the
page's other requests):

| Request | Before task 9 | After |
|---|---|---|
| the inbox's tasks route, `limit=0` | 667 ms | 19 ms |
| the inbox's page of its injected items (50) | 635 ms | 59 ms |
| the inbox's page of its new items, ready first | 266 ms | 15 ms |
| the inbox's tally | 421 ms | 15–27 ms |

To take them again (each after its change, with `atm service --refresh` on the build installed), a curl config in a
scratch folder:

```
silent
output = "<scratch>/body.out"
write-out = "%{http_code} %{size_download}B %{time_total}s\n"
```

then, with this repository's project ID from `api/projects` (`cb66fd8c` here):

```
curl -K <scratch>/timing.curlrc http://localhost:8765/api/projects
curl -K <scratch>/timing.curlrc -G -d limit=0 http://localhost:8765/api/v1/projects/<id>/tasks
curl -K <scratch>/timing.curlrc -G -d limit=50 http://localhost:8765/api/v1/projects/<id>/tasks
curl -K <scratch>/timing.curlrc -G -d collection=inbox -d limit=50 http://localhost:8765/api/v1/projects/<id>/tasks
curl -K <scratch>/timing.curlrc -G -d collection=inbox http://localhost:8765/api/v1/projects/<id>/tally
curl -K <scratch>/timing.curlrc -G -d collection=inbox http://localhost:8765/api/v1/projects/<id>/tasks/<an item's key>
curl -K <scratch>/timing.curlrc http://localhost:8765/api/v1/projects/<id>/inbox/asked
```

## The tasks

### Foundation

1. **`Project` owns the vocabulary.** `Project` loses `sprints`, `releases` and the legacy `phases`; the sidedb
   project DAO reads and writes the status items with the project item; an update writes the project as given. Unit
   tests for the three project DAOs.
2. **The sprint and release DAOs** in the three stores, on `TaskStore` and `Store`, with unit tests.
3. **Archived tasks** as a condition of the task DAO in the three stores, with unit tests.
4. **Tests of what is built:** the in-memory listing, `StoreVariant` (a position from another store refused),
   `StoreView`'s collection condition, the memory DAOs.
5. **atm-lib's `Project` owns the `TaskStore`** and hands out a `StoreView` of the collection it is on; switching
   collections changes the view's collection; the actor is set once, on the store; `task_dao()` and `project_dao()`.

### The fix

6. **Measure first:** `api/projects`, the tasks route (`limit=0` and a page) and the Inbox tab's first item, against
   the numbers above, again after each of 7 to 9.
7. **The tasks route:** a page is one task DAO `list` with the filter, order, page size and position, and the
   project from the project DAO; no whole read, nothing worked out from every task.
8. **`api/projects`:** a project's card from the project DAO and the store's counts, reading no task.
9. **The Inbox tab:** a page from the inbox view's task DAO.

### No whole reads left

10. **The read callers** on the DAOs: status, summary, stats, the sprint views, the snapshot, the rest of query, the
    commit's key and names, and the settings-only callers (workflow, logo, repository, the project's ID and key).
    Decided with Hakan (2026-12-27): `Dao<Project>` stays a DAO like the others, with IDs and listing, since a store
    on GitHub issues or Jira may hold many projects. atm-lib's `Project::settings()` is the layer above it: the
    project its configuration names (`project = <id>`), else the only one its store holds, the defaults while it
    holds none; a store holding several with none named is refused. The key helpers (`key_of`, `with_key`,
    `keys_format`) take that `Project`, not the whole record. `CollectionData` holds the project's configuration, so
    a collection's vocabulary and `Project::settings` read the project the same way. Decided with Hakan
    (2026-12-28): atm no longer previews an unmigrated project's phases as sprints, which only the whole settings
    record could read. Its tasks are in no sprint until `atm db migrate` makes the phases sprints.
11. **The writes** on the DAOs: `changes/scope.rs`'s whole snapshot becomes reads of the tasks named and DAO updates;
    settings changes through the project DAO. Decided with Hakan (2026-12-28): a change's settings are no longer one
    update of the whole settings record but a project update and each sprint's and release's creation, update or
    deletion; a sprint's order is its `manual_order` (one put after another goes halfway to the next; one without it
    keeps its stored place), so a creation says where it goes. Refusing a write whose record moved since it was read
    is ATM-1376's, on sidedb's optimistic locking. Decided with Hakan (2026-12-28): each task, project, sprint and
    release carries the version its store gave when it was read (`RecordVersion`: opaque, never stored, never part
    of a record's value). No setter: it arrives only with a store's read, in the fields its decoder reads
    (`RecordVersion::READ_FIELD`, never written; CR-604), so a version is never put on a value it wasn't read with,
    nor moved from one record to another. An update
    names the version its new value arrived with from its read. On sidedb a change set's write
    starts from what its writer read, at that version: another writer's change to another field is kept, one to the
    same field refuses the whole change with `Conflict`, nothing written. A DAO update has no read value of the
    caller's to start from, only the version, so it is refused when any field it writes moved since. The JSON and
    memory stores give no versions and keep their own checks.
12. **`atm doctor`** on `Store::doctor()` and paged reads; archive and convert, which read everything by nature, paged.
13. **The `Store` trait shrunk:** `project_record`, `settings_record`, `get_task`, the derived-read defaults and
    `ItemSnapshot::refresh` (sidedb's whole-feed replay) deleted. Decided with Hakan (2026-12-28):
    - Keys two clones gave alike are found by one count of each collection's tasks grouped by number, from sidedb's
      index, after each sync and each run of changes the syncer follows; the task made first keeps its number (the
      lower ID when made at once), the others move to the next free ones.
    - The derived reads are task DAO queries: `ready`, `ready_unsure`, `blocked`, `status_kind` and `rank` are fields
      every store answers. `Dao::count` counts by a field when asked (`FieldCounts`), so a sprint's counts by kind are
      six grouped counts, whatever the number of sprints. A page is the task DAO's counts and lists
      (`atm_db::task_page`), none when a store can't answer it exactly.
    - A query has no OR between conditions, as sidedb's has none: "these sprints or the backlog" is one test,
      `FieldTest::OneOfOrEmpty`, which sidedb answers with `is_in` and a null. sidedb is asked to document that
      (SDB-IN-24).
14. **The tests reading the whole record** (about 45) read through the DAOs, with one shared helper. Done along
    with 10 to 13: no test reads `store().record()`; atm-lib's and the front ends' unit tests read the settings and
    working tasks through `atm_lib::test_reads::whole_record` (the project, sprint, release and task DAOs). atm-lib's
    integration tests keep a copy in their fixtures, as `test_reads` comes with the `memory` feature they don't turn on.
15. **What stays on `Store`** (decided with Hakan, 2026-12-28): the Store is a database of one project's records; a
    method stays only when every store (files, sidedb, a Jira one) has it naturally. It keeps the DAOs, `cursor`
    (one position across its collections, each DAO's `changes` since it) and `subscribe`, `exists` and `create`, and
    promises **no transaction**: sidedb, like Jira, has none across records, so writes are each DAO's, refused when
    the record's version moved, in a grouping scope with no all-or-nothing promise, and atm-lib's rules are safe to
    run again after a partial write (ATM-1384). The rest folds into `refresh`, `report` and `capabilities`
    (ATM-1385), moves behind an optional `replica()` (ATM-1386), is read through the DAOs (ATM-1387, ATM-1388), or
    moves to version control and the local record (ATM-1389).

7, 8 and 9 can start once 5 is done, apart from each other and from 10 to 14.

## The page in one request (ATM-1352, a design to review)

### What the Kanban tab asks today

Four waves, each waiting for the one before:

1. the workspaces, then `api/projects`: not the tab's own needs, but the loader finds the project the address names in
   that list before it asks for anything of it (`PageLoader.#refreshProjects`, then `showRoute`);
2. the project's facts (the tasks route with `limit=0`), its claims, its tally, its stats and its sync line;
3. its sprints and releases (`loadPlan`), which the page needs to turn its filters into a list query (*the active
   sprint* into its ID);
4. the filters' tally (the facets), then each column's first page, one request per column, once the board has
   rendered; and, whatever the tab, the graph (`ViewPanel`'s prefetch while idle) and the history (the Activity pill).

The auto-refresh asks waves 2 to 4 again.

### The change

**One route per tab, its answer named for it:** `GET …/projects/<id>/kanban?<the address's filters>` answers a
`KanbanPage`: everything the Kanban tab shows before anyone scrolls or opens something.

| Part | Made from |
|---|---|
| `heading`, a `ProjectHeading`: what the header, the scope bar and the filters show around any tab (below) | |
| `columns`: each status column's first page, its total and its kinds | one `Dao::count` and one `list` per column, `Query` from the filters |

`ProjectHeading`, the same in each tab's answer:

| Part | Made from |
|---|---|
| `facts`: the project, its vocabulary and workflow (what `limit=0` gives now) | the project DAO |
| `sprints`, `releases` | the sprint and release DAOs, figures from the task digest |
| `claims`, `sync` | as their routes make them now |
| `tally` (the whole project) and `facets` (the filters') | the task digest |
| `stats`, `activity` (what the Progress and Activity pills show) | the task digest |

- **From the address alone:** the workspace and the project are in the address, so the tab's request goes out at
  once and waits for no list. A project the workspace doesn't list answers 404, and the page shows that as it shows an
  unknown project now. The workspaces and the projects belong to the shell, the switchers and the Overview, and their
  lists load beside the tab's request, not before it.
- **The filters as the address has them** (`sprint=active`, `release=next`, …). The server turns them into the list
  query itself, as it holds the sprints, so nothing waits for `loadPlan`.
- **The other tabs, each its own route and answer:** `…/list` a `ListPage` (the heading and the first group
  pages), `…/graph` a `GraphPage` (the heading and the graph), `…/progress` a `ProgressPage` (the heading and the
  history). The graph and history are no longer prefetched on other tabs. The Activity pill's
  figures come in `activity`; its deep dive asks for the history when it opens.
- **Each part is a run of store calls, one after another**, on the digest the service keeps and the DAOs. None reads
  every task, so the page stays under 10 ms on this repository.

**Refreshing:** the answer's `ETag` is the store's `cursor()` with the request. The page asks again when atm says
the project changed (the changes route the page already waits on), or on the timer, with `If-None-Match`: nothing
changed answers 304 at once. When something changed, the page comes back whole, as a page is a few KB.

**The dashboard:** `PageLoader` asks for the tab's page once per address and fills what the separate loads filled before
(the facts, claims, tally, sprints, releases, stats and sync). `ListSource`'s groups start from the answer's columns,
and `GroupPages.next()` still asks the tasks route for the next pages when a column scrolls. The other routes stay,
for the views that ask for more and for the CLI suite. The Overview keeps `api/projects`.

### Steps

1. `ProjectHeading` and `KanbanPage` in atm-lib (`project_heading(project, filters)` and
   `kanban_page(project, filters)`) and the `kanban` route in atm-api, with unit tests over a memory runtime.
2. The dashboard's Kanban tab on it, the separate loads left for the other tabs.
3. `ListPage`, `GraphPage` and `ProgressPage`, their routes, and their tabs on them. The graph route was taken, so
   the Graph and Progress tabs' routes are `…/graph-page` and `…/progress-page`.
4. Measured with the browser script: one request, under 10 ms.

### Measured after step 3

2026-12-29, a release build of this branch serving this repository (on sidedb) from a state folder of its own,
nothing else asking it, each tab's request with the active sprint as its filter, warm (the second request; the first
opens the store's databases, about 150 ms more):

| Request | Answer | Time |
|---|---|---|
| `…/kanban` | 282 KB | 114–122 ms |
| `…/list?by=sprint` | 336 KB | 68 ms |
| `…/graph-page` | 696 KB | 20 ms |
| `…/progress-page` | 1.5 MB | 23 ms |

The heading is about 19 ms, its parts each on a thread (the facts 7 ms, the tally 19 ms). The Kanban page's time is
its columns, 104 ms: six pages one after another, each its store page (4 to 9 ms), its tasks with those they name and
those naming them (3 to 17 ms) and where their commits are (about 5.5 ms each, whatever the column). Under 10 ms
needs the columns in parallel, or fewer reads per column, or only what changed (ATM-1354).

### The follow-up

A tab's parts that changed only, rather than its whole page, from the task DAO's `changes`: ATM-1354, done
after this one whatever the page's time.

## Only what changed (ATM-1354)

### What a refresh asks today

A tab's page comes whole on every load: the first, a change atm tells of (the changes route the page waits on), the
Reload button, the timer. On this repository that is 114–122 ms and 282 KB for the Kanban tab, whatever changed, and
the same again when nothing did.

### The change

**A page says where the data stood.** Each tab's answer (`KanbanPage`, `ListPage`, `GraphPage`, `ProgressPage`)
gets `cursor`: the store's cursor (`Store::cursor`), read before any of its parts, so a change made while the page
is made is in the next refresh, never lost.

**A refresh names it.** The page asks again with `since=<cursor>` beside its filters. The route reads what changed
since: the task DAO's `changes`, and the project, sprint and release DAOs'. It answers one of:

- **The whole page**, as now, when a DAO says `Reset` (the task files' store says it whenever its data moved, so on
  that store a refresh stays the whole page), or when the page's own settings changed (the project's vocabulary,
  which names the columns and the filters).
- **What changed**, a `…Changes` answer per tab, with the new `cursor`:

| Part | When it comes | Made from |
|---|---|---|
| `claims`, `sync` | always: they change outside the store's data | as now (cheap) |
| `tally`, `facets`, `stats` | a task changed | the task digest, as now |
| `sprints`, `releases` | a task, a sprint or a release changed | as now |
| `changed`: the IDs of the tasks made, changed or removed | a task changed | the task DAO's `changes` |
| the tab's own part, below | a task changed | |

The tab's own part:

- **Kanban:** every column's `total` and `kinds` (a count each, cheap), and the first page only of the columns a
  changed task is in now. The page drops a changed task from any other column it shows it in (it left that column),
  and takes each column's total and kinds as answered.
- **List:** the same, by group: every group's total and kinds, the first page only of the groups a changed task is in
  now.
- **Graph** and **Progress:** the changed tasks' nodes, and the IDs removed. The page puts each node in place of the
  one with its ID, and drops the removed.

Nothing changed in the store: only `claims`, `sync` and the `cursor`, a few hundred bytes.

**The dashboard** keeps each tab's cursor with its answer, and asks with it on every refresh of the same tab, project
and filters. A changed filter, another tab or project, or an answer it can't place (a cursor of another store after
a conversion: the route answers the whole page then) asks for the whole page.

### Why not narrower

A changed task's old column isn't in the store's change, which keeps each record as it is now. The page knows where
it showed it, so it drops it there itself; the server never needs the page's state. A column the change didn't touch
keeps its cards, and its total and kinds are counts, so a task moving between two columns re-reads one column's page,
not six.

### Steps

1. `cursor` on the four pages, `since` read by their routes, and the `…Changes` answers in atm-lib
   (`kanban_changes(project, filters, since)`, and the same for the others), with unit tests over a memory runtime:
   each part present exactly when its inputs changed, `Reset` and a vocabulary change answering the whole page.
2. The dashboard's page loader asks with the cursor and applies each tab's changes: the board's and the List's
   columns or groups, the graph's and the history's nodes.
3. Measured as ATM-1352 was: a refresh after one status change, and one after none.

### Measured after step 2

2026-12-29, as ATM-1352's (a release build of this branch serving this repository on sidedb from a state folder of its
own, the active sprint as the filter, warm):

| Request | Answer | Time |
|---|---|---|
| `…/kanban`, the whole page | 280 KB | 117 ms |
| `…/kanban?since=`, nothing changed | 619 B | 7–10 ms |
| `…/graph-page?since=` and `…/progress-page?since=`, nothing changed | 646 B | 7–10 ms |
| `…/kanban?since=`, one task moved from review to in progress | 181 KB | 59–72 ms |

After the status change, the columns are 4 KB: the In progress column's page, the five others counted (In review
among them: the page drops the task there itself). The rest is the heading's parts a task's change reads again: the
sprints with their figures (76 KB), the stats (51 KB), the tally and the facets (40 KB). A refresh after a change
smaller still would send those parts' changes, not the parts.

The List refreshes each of its groups apart, as before: its route takes `since`, and the List's source can move to it.
