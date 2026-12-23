# ADR-017: atm keeps a project's tasks, inbox and reviews in sidedb, as a choice beside today's stores

- **Status:** accepted, 2026-12-19 (ATM-1076, A1 of [atm on sidedb](../git-ref-store-design.md); approved in CR-449)
- **Amended by:** [ADR-018](ADR-018-reviews-redesign.md) (the reviews redesign) in §2's *review rounds are recipes*:
  a round is one commit and its note, its diff derived from the round before; and ATM-1084 in §1: the reviews in a
  database of their own, not the tasks'.
- **Replaces:** [ADR-013](ADR-013-stores-addresses-and-config.md) §4's cross-machine coordination (the
  `CoordinationService`'s shared tier, its backends' table and case C5), for every store; and, for projects on sidedb,
  [ADR-012](ADR-012-atm-changes-for-multi-user-workflows.md) §5.2's two channels and §5.3's `Sync` over git (atm on
  sidedb syncs through sidedb). ADR-012 §6's conflict classes stay, carried out as below (§5).
- **Amends:** ADR-013 §1 (two new kinds of store, `items`) and §5 (their keys in a `ProjectConfig`); ADR-012 §5.2's
  signal ref becomes the `json-git` store's own detail (ATM-1072), not a coordination backend.
- **Context:** ATM-IN-56 asked for task data kept in git but never in the working tree. The design
  ([git-ref-store-design.md](../git-ref-store-design.md), reviewed in five rounds: CR-414, CR-422, CR-441) grew from
  JSON files on a ref into atm on a data store of its own, [sidedb](../sidedb-design.md), now a crate of its own
  (`solo-swe/sidedb`, on crates.io). Four spikes put it through atm's needs:
  - [the Loro spike](../item-store-spike.md) (ATM-1065): one Loro document per item, an SQLite index and git sync
    carry atm's data; go;
  - [the sidedb 0.1 spike](../sidedb-0.1-spike.md) (ATM-1108): the released crate on Linux and Windows; go, with
    Windows' git costs and seven issues filed in sidedb's inbox;
  - [the sidedb 0.2 spike](../sidedb-0.2-spike.md) (ATM-1125, approved in CR-447): 0.2 answers most of those issues;
    go, with a per-call cost to raise with sidedb (SDB-IN-9), and a count that loads every match (SDB-IN-8);
  - [the sidedb 0.3 spike](../sidedb-0.3-spike.md) (ATM-1126): 0.3 fixes both. A call costs 0.03 to 0.3 ms whatever
    the database's size (0.2: 3 ms at 10,000 tasks), and a query counts or lists IDs without loading items; go, with
    nothing in it a problem for atm.

## Problem

A project's tasks live in `tasks.json`, its inbox in `inbox.json`, its reviews in folders of files, all in the working
tree, and its claims in the clone's git folder:
- **Task data rides on code branches.** A status changes in a commit, travels through a PR, and differs between
  worktrees and branches until they merge. A second machine learns who is on what only after a merge, so ADR-012 needed
  a signal ref beside the record, and ADR-013 a coordination service beside both.
- **Merges are line-based.** atm's merge driver resolves `tasks.json` field by field, but two people editing one
  description keep only one edit.
- **Files grow.** Finished tasks are archived to keep `tasks.json` small; review rounds store their diffs, 41 MB here.
- **Claims lock.** A handover, a restarted session or a person taking over has to go through to do, in progress and its
  review again (ATM-974's cases 1 and 3, ATM-1020).
- **Watching is polling.** File watchers, `ETag`s built from file stamps and the dashboard's 5-second polling.

## Decision

### 1. sidedb is a store atm offers, chosen per project and per store

- A project's **task store** and **review store** (ADR-013's parts) each get a new kind, `sidedb`, implemented over
  sidedb: `store = sidedb` and `reviews = sidedb` in the project's config, set separately.
- **Each in a database of its own** (amended by ATM-1084, in place of one database for both): the tasks' `atm`
  (`store.database`), the reviews' `atm-reviews` (`reviews.database`, `reviews.sync_interval`), its schema
  atm-review's, so each store owns its kinds and either can be on sidedb without the other. A task and a review keep
  each other's IDs (a task's `code_reviews`, a review's covered tasks), never a link across the databases, and atm-lib
  works out what spans both (a task's reviews and where each stands) from them. A review a task names that this clone
  hasn't synced yet is shown as not synced, never as missing. The reviews' database is made by their first write, or
  by the first watch that follows it, and synced at once, so it reaches the remote with its schema. A store syncs
  its clone's repository once before it first opens the database, which takes in one another clone made (ATM-1212).
- **The inbox goes with the task store,** as ADR-013 §1.1 has it: on a project whose `store` is `sidedb`, its items
  and their threads are `inbox_item`s in the same database (§3), linked to the tasks they became, and `inbox.json`
  and `inbox-archive.json` go. The `InboxStore` trait stays as it is, its rules apart from the tasks'.
- **Today's stores stay** supported: `json-git` for tasks and the review folders. Nothing is retired by this ADR.
- **The default for new projects** is decided after the integration, by ATM-1073's analysis (A12's benchmark, real
  concurrent merges, a sprint of dogfooding, the three platforms, hosts that refuse custom refs). If it finds no issues,
  new projects get sidedb.
- **Behind the traits atm has:** atm-lib's rules see the `Store` and `ReviewStore` as today; the adapter maps them onto
  sidedb's items, queries and writes, and assembles what the rules read (`ProjectRecord`, `ChangeData`) from the index
  and the documents a rule touches. The JSON store's leaks are closed first (A2a to A2d), so nothing above the store
  knows files.
- **`atm db convert --to sidedb`** and **`--to json-git`** move a project both ways with nothing lost (A8), its inbox
  with its tasks.

### 2. Where the data lives

- **The database** is named `atm` (`store.database`); its ref is `refs/sidedb/db/atm`, a custom ref, so no CI run,
  PR or branch rule applies; its remote is sidedb's setting (`origin` by default).
- **The local store** is where sidedb keeps it, in the clone's common git folder, shared by every worktree, never in the
  working tree or committed. Its name and format are sidedb's: atm opens it only through sidedb.
- **One status per task, the same in every worktree and branch,** as a task tracker keeps it. Where the task's work is
  (its commits, their branch, its PR, merged or not, the release that holds it) is derived from version control and
  shown beside the status, never a second status.
- **No archive** for projects on sidedb: lists come from the index, a command loads only the items it needs, and
  sidedb trims an item's history itself. `atm db archive` says a project on sidedb needs none.
- **Review rounds are recipes,** never stored diffs (ATM-1071, for every review store): a round is a commit range, its
  head kept reachable under a ref of its own; its diff is computed when shown and cached locally.

### 3. The data model as sidedb's schema

- **Kinds:** `project`, `status`, `sprint`, `release`, `task`, `inbox_item`, `review`, `round`, `comment`, with the
  fields and links of the design's §2.1. A description, an inbox item's text and a comment's body are text, merged
  character by character.
- **The schema is built from atm's JSON Schemas** (`crates/atm-common/schema/`), which stay the one source: the kinds,
  the indexed fields (what atm filters on) and the searched ones. atm sets its own schema; it never takes a schema a
  pull brings as its own.
- **Data-model changes are lenses** from the version before (add, drop or rename a field or a kind; convert a value),
  not rewrites: items are translated as they are read. This replaces `atm db migrate`'s rewrites for projects on
  sidedb. The schema syncs with the data, so a clone on an older atm holds the newer schema after a sync: it keeps the
  fields it doesn't know, writes none of them, and says the database is newer than atm (0.2 spike, *What it changes*
  4).
- **Derived data in CEL where it can be:** a task's ready and blocked, a review's open comments, and the events the
  stats, timeline and agents views count. What CEL can't do (overdue, which needs a clock; waiting-for, two hops away)
  stays in atm, at read time.
- **Counts over many tasks** come from sidedb, never from a count derived over a sprint's neighbors (0.1 spike: 175 ms a
  write in a sprint of 2,000). How, follows the 0.2 spike, settled in CR-447: in 0.1 a task named its sprint in an
  indexed field and counts were queries; in 0.2 a link costs nothing and a sprint's counts are **aggregates**, kept as
  each task changes, right across clones. Counts over time come from events. 0.3 keeps them aggregates: queries
  would now do too (1.5 ms for a sprint's four counts), but an aggregate is read with its sprint, can be queried, and
  is right across clones (0.3 spike, *What it changes* 3). A filter's count and a long list use `Items::count` and
  `Items::ids`, loading only the items shown.
- **Statuses have fixed ids and a kind:** a status's id is fixed once made, its label is what a person edits; a task's
  status holds the id and its kind together. The statuses are items of the project, so adding one or renaming it
  syncs as data, not as a new schema. `atm db convert` keeps today's ids as the fixed ones.
- **Keys** stay atm's (ADR-009): numbers given locally; after a pull, of two tasks keyed alike the one with the higher
  item ID takes the next free number, a rule every clone applies alike.

### 4. Who is on a task: owner, worker, heartbeat, and no lock

Replaces ADR-013 §4's coordination service and claims, for every store (ATM-974 designs the model; this ADR records
its shape):
- **owner:** the person answerable for the task (ADR-012's assignment); **worker:** who is on it now, an agent session
  or a person; **heartbeat:** when the worker was last seen, renewed by its commands. They are the task's own fields.
- **They inform, they never refuse.** `atm loop next` skips a task with a live worker other than itself. Taking a task
  with a live worker on purpose (a handover, a new session, a person) takes it over in one step, recorded in its
  history, the old worker told at its next command. A person is never blocked by an agent. An idle worker is shown as
  idle, and anyone may pick the task up.
- **Two takes made apart** are a concurrent write on `worker`, settled by the schema's rule: the earlier take wins
  (§5). Nothing waits for the network.
- **What stays on the machine:** one code-changing agent per working copy (ADR-013 C2) and a session's current task
  (C3), kept locally as warnings naming the other session, not refusals.
- **On sidedb** the fields sync with the task. **On `json-git`** the fields are in `tasks.json` and the heartbeat is
  local, as a live worker can't be committed every few minutes; the signal ref is that store's way of learning others'
  workers (ATM-1072). The rules read one fact any store gives: someone else is working on this task.

### 5. Concurrent writes: ADR-012 §6's classes as rules in the schema

sidedb 0.2 has no `Hook`; a resolve rule is a CEL expression in the schema (`Lens::resolve`), run by the sync that
finds the clash, its choice written as that replica's change and pushed, so every replica reads the same value. A rule
can decline, leaving the merge's pick and reporting the clash.
- **`status`:** the further kind wins (to do, active, review, done), read from the values' kinds, so one rule serves
  every project. Two statuses of one kind, or done against skipped, decline.
- **`worker`:** the earliest take wins.
- **Every other single-value field** (name, type, priority, sprint): no rule. The clash is reported, and atm writes a
  `conflicts` entry for a person (ADR-012 §6's *needs a person*), keyed by the clash's revisions so two replicas
  reporting it make one entry. The value shown until then is the same on every replica.
- **Text and lists** (descriptions, notes) merge and never clash.
- **The value the merge kept is never taken as the answer** where a rule applies: it is arbitrary (the 0.1 spike's
  status came out differently in two runs).

The 0.2 spike checked this: a rule's choice is written on both clones and a clash it settles isn't reported; a field
with no rule is reported once, with both sides and the kept value.

### 6. Sync, the change feed and authorship

- **Sync is sidedb's, in the background,** every minute by default and soon after a write, backing off while the remote
  fails; no command waits for the network, and atm has no scheduler of its own. `atm service` follows each project's
  change feed, which syncs when due, so the service is the background sync. A command run with no service pushes its
  own write if due. `atm sync` syncs at once. Offline, writes stay local, and sidedb's sync status is the dashboard's
  sync line. (Since 0.2 the schedule is a per-replica setting and a due sync runs in whatever call finds it due, as
  0.3 keeps it; a handle that never syncs on its own is a proposal to sidedb, not filed: 0.2 spike *For sidedb* 3, still
  open in 0.3's.)
- **The change feed replaces file watchers, file `ETag`s and polling:** which items changed, from this process, another
  or a pull, in under 100 ms; its cursor is the version the `ETag`s and the page's updates come from. Each agent's
  review watch follows it too (20 idle watchers cost almost nothing).
- **Writes carry atm's actor as their author** (the agent's session or the person), as `created_by` does today: a
  claim, not proof.
- **In atm's processes:** a sidedb handle can move between threads but not be shared, so atm-api holds one per project
  behind a mutex, called through `spawn_blocking`, with the feed on a handle of its own.

### 7. History and undo

- **Every write is a revision** in its item's history, with its author, time and the fields it changed: a task's
  details show it (A13).
- **Undo is atm's to build.** sidedb declined an undo of one commit (SDB-IN-3). Since 0.2 it reads a database at a past
  revision and reverts items or the whole database to one. So atm offers undo at a sync's granularity: it reads the
  item at the revision before and writes back only the fields the change named, keeping later changes to other fields.
  A whole project is restored with sidedb's revert.

### 8. sidedb as a dependency

- **By version from crates.io,** pinned exactly while it is 0.x. It brings `loro` (MIT), `rusqlite` with bundled
  SQLite, and `cel` with its parser, all through `cargo deny`.
- **Its encoding:** Loro's binary format has no stated compatibility promise across 1.x; sidedb pins `loro` and owns
  the policy ([sidedb §4.3](../sidedb-design.md#43-encoding)). atm keeps its own encoding fixtures, so an upgrade that
  breaks reading old data fails a test first.
- **What is sidedb's to fix is filed in its inbox,** on the user's word, never worked around in atm: 0.1's spike filed
  SDB-IN-1 to SDB-IN-7, and 0.2 answers six of them; 0.2's spike filed SDB-IN-8 and SDB-IN-9, and 0.3 answers both.
  0.3's one breaking change (`Items` gains `ids` and `count`) touches only an application implementing `Items` itself,
  and 0.2 and 0.3 open each other's stores.

## Consequences

- **What users get:** no task files in commits; one status in every worktree, with where the work is beside it; tasks,
  reviews and who is on each synced between machines within a minute, without a PR; nothing locked; both edits kept
  when two people edit one description; no archive; every item's history; live updates in the dashboard without
  polling; search.
- **What it costs:**
  - **A new dependency at the core of atm's data,** young (0.x) and ours to watch, and through it Loro's encoding.
  - **The data isn't readable with plain git tools:** atm reads and exports it as JSON, and sidedb's own command reads
    it.
  - **Git costs what git costs, and more on Windows.** On Linux in 0.3: the first push of 10,000 tasks 0.43 s (one
    pack since 0.2), a push of one change 0.048 s, a pull of one change 0.041 s, a new clone's first pull of the 10,000
    1.85 s. 0.3 left git as 0.2 had it. On Windows the only number is 0.1's first push, 57 s, before pushes were one
    pack; 0.2 and 0.3 haven't been measured there (A11, and the 0.3 spike's probe is ready for the Windows VM).
  - **A call's cost is not one of them since 0.3:** 0.2's 3 ms a call at 10,000 tasks is 0.03 ms for a read and
    0.24 to 0.29 ms for a status change in 0.3, flat in the database's size, so a command or a view makes as many calls
    as it needs (0.3 spike). The server's 200 requests take 28 ms, as in 0.1. Windows is to be measured again (A11):
    0.2's per-call cost was three times Linux's there.
  - **Hosts that refuse custom refs** can't hold the data ref; ATM-1073 says what a project there gets.
  - **A larger build:** an adapter, the stores moved, conversion, the dashboard on the feed. The tasks are A2 to A13 in
    the design's §5.
- **For security** (`docs/security-architecture.md`, A11): the data ref is a new place data comes from, written by
  anyone with push rights without a reviewed PR, so item text stays data, never commands, for agents and the dashboard;
  the rounds' refs are another; no item text goes into commit messages atm writes; a schema a pull brings is data, its
  expressions bounded by sidedb, and atm sets its own; sidedb checks each document a pull brings before importing it
  and runs git with fixed arguments, without the user's hooks.
- **What stays as it is:** the project's folder (config, README, logo), workspaces, version control, and every
  project on `json-git` and review folders.

## Alternatives considered

- **JSON files on a ref** (the design's round 1): no merge inside a text, files to compact, and claims still beside it.
- **Loro used directly by atm:** what the first spike did; a crate of its own keeps the item store's rules (the index,
  sync, trimming, checks) out of atm and usable by other apps.
- **Claims across machines** (ADR-013 §4's shared tier: the signal, a shared atm, a database): each locks or needs a
  server; the owner, worker and heartbeat inform without either.
- **Counters kept on the sprint by atm:** drift when two clones count the same change (0.1 spike, sections 13 to 15).
- **sidedb as the only store:** would make a young dependency mandatory and drop plain-git readability for everyone;
  the default waits for ATM-1073.
