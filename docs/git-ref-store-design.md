# Design: atm on sidedb, for its tasks and reviews (ATM-1061)

- **Status:** draft for review with Hakan, 2026-12-18, round 5.
  - **Round 6** (2026-12-20, the sprint *atm on sidedb* planned): [ADR-017](adr/ADR-017-atm-on-sidedb.md), accepted,
    is the decision, and it is up to date with sidedb 0.3. Where this document disagrees with it, the ADR holds. This
    document's API names are 0.1's: since [0.2](sidedb-0.2-spike.md) a database is a handle opened from
    `GitRepository`, sync is the replica's `Settings` and `sync(if_due)` (no `sync_through` or `sync_if_due`), a task
    links to its sprint, which keeps its counts as aggregates, and undo is atm's to build (SDB-IN-3 was declined).
    [0.3](sidedb-0.3-spike.md) adds `Items::count` and `Items::ids` and makes a call's cost flat. Reviews follow
    [ADR-018](adr/ADR-018-reviews-redesign.md): a round is a commit and its note. The tasks (ATM-1079 onwards, and
    ATM-1164 to ATM-1166 split from A3) were rewritten to match; read them and the ADRs, not §5's table, for what to
    build.
  - **Round 5** (CR-441): sidedb drops `Hook`. Its derive was the schema's expressions already, and its resolve
    becomes a rule in the schema. atm's merge rules follow it (§2.3), and statuses get fixed ids and kinds so one rule
    serves every project (§2.1's *Statuses*, §6 question 11).
  - **Split in CR-422:** sidedb itself (its model, sync, storage and plan) is [its own design](sidedb-design.md),
    which seeds its repository. This document is how atm uses it, and stays here.
  - **This round** (ATM-1108): sidedb 0.1.0 is released, and does more than round 3 assumed. Its docs were read and a
    second spike put the released crate through atm's needs on Linux and Windows ([its report](sidedb-0.1-spike.md)).
    What changed is marked *(round 4)*: sidedb's layout and schedule (§2.2), derived data and lenses from the schema
    (§2.1), the change feed (§2.2, §4), undo and stats (§2.1), the plan (§5) and two new questions (§6).
  - **Round 3:** §5 is the task plan the spike leads to (ATM-1065, [its report](item-store-spike.md)).
  - **Earlier:** round 1 put tasks on a git ref as JSON files. In round 2, Hakan's comment in CR-414 widened it to a
    data store for arbitrary items, a public crate of its own, serving atm's task store, review store and claims, and
    making archiving unnecessary.
- **From:** ATM-IN-56: task data kept in git but never in the working tree, the default for new projects if it works
  well.
- **Builds on:** [sidedb's design](sidedb-design.md). [ADR-013](adr/ADR-013-stores-addresses-and-config.md), where a
  project is its parts (its store, its reviews, its version control), opened by scheme from its `ProjectConfig`.
  [ADR-012](adr/ADR-012-atm-changes-for-multi-user-workflows.md) §5–6 covers sync and its merge classes.
  [ADR-009](adr/ADR-009-task-keys-plain-from-creation.md) covers numbers that clash in a merge.
- **Needs an ADR:** yes. A new dependency at the core of atm's data, and three stores moving onto it, change ADR-013's
  parts and ADR-012's merge. §7 lists the decisions it would record.

## 1. Summary

atm keeps its project data in [sidedb](sidedb-design.md): an adapter maps the project's tasks, sprints, releases,
meta, inbox and reviews to kinds of items, and implements ADR-013's store and review store over sidedb, behind the
traits they already have. Who is on a task becomes the task's own fields (§2.2), so claims need no store.

```mermaid
flowchart TB
  subgraph atm["atm"]
    L[atm-lib rules] --> A[adapter: Store, ReviewStore]
    A --> K["atm's schema: kinds, derived data, merge rules"]
  end
  A --> S["sidedb 0.1 (a crate atm depends on by version)"]
  S -- "git push / fetch refs/sidedb/db/atm" --> O[(remote)]
```

What it changes for users, beyond round 1's (no task files in commits, one status in every worktree, sharing without
a PR):
- **No archive.** Finished tasks stay where they are. Lists come from sidedb's index, and a command loads only the
  items it needs, so 50,000 done tasks cost what their index rows cost.
- **Two people editing one description both keep their edits.** A description is Loro text, merged character by
  character.
- **Reviews, and who is on each task, sync like tasks.** A task's worker on one machine is seen on another after a
  sync, so two machines' loops don't take the same task (today claims are per clone), and nothing is locked: a
  handover or a new session takes a task over in one step (§2.2).
- **Nothing of a review in the working tree:** its comments, decisions and rounds are items, and a round stores how to
  compute its diff, not the diff (§2.1, ATM-1071).
- **Every item's history,** by whom and when, and **undo** of a change *(round 4)*.
- **Live everywhere** *(round 4)*: sidedb's change feed tells the dashboard and the watches what changed, in under
  100 ms from another process's write, instead of file watchers and polling.
- **Search,** over task names, descriptions, inbox items and comments, from sidedb's full-text index *(round 4)*.
- **Machines needn't upgrade atm together** *(round 4)*: an older atm reads and keeps the fields a newer one added,
  and is refused only when it writes one.

What it costs:
- **A new dependency at the core of atm's data:** sidedb, and through it `loro` (MIT), whose binary encoding has no
  stated compatibility promise across 1.x ([sidedb §4.3](sidedb-design.md#43-encoding)).
- **The data isn't readable with plain git tools any more** (round 1's JSON files were): atm reads it, and exports it
  as JSON. sidedb's own command reads it too (`sidedb log`, `history`, `export --at <commit>`) *(round 4)*.
- **Git is slow on Windows for large pushes** *(round 4)*: in the spike, a first push of 10,000 tasks took 57 s there
  (1.1 s on Linux), a new clone's first pull 7.5 s (1.7 s), and a push of one change 0.8 s (0.07 s). The first push's
  cost is sidedb writing each item as a loose git object; one pack writes the same in 0.17 s. Filed in sidedb's inbox
  (SDB-IN-1 and SDB-IN-2, §6 question 10). Pushes run in the background, and this project's 1,100 tasks would take
  about 6 s once.
- **A larger build than round 1:** an adapter, three stores moved, conversion.

## 2. atm on sidedb

### 2.1 The kinds

| Kind | Fields (text in italics) | Links |
|---|---|---|
| `project` | key, name, vocabularies (its statuses are items, below), workflow, components, review modes, repository | none |
| `status` *(round 5)* | its id, fixed once made; label; kind; order | none |
| `sprint` | name, goal, release, due, state, order | none |
| `release` | name, state, PRs | none |
| `task` | key, name, *description*, status (its id and its kind, *Statuses* below), type, priority, labels, files, sprint, review mode, `with`, owner, worker and its heartbeat (§2.2), timestamps, notes (a list) | `depends_on` → task (another project's too, ADR-007), `from` → inbox item; its sprint a field, not a link (*Stats*, below) |
| `inbox_item` | key, *text*, state, replies (a list) | `became` → task |
| `review` | key, title, state, decision | `about` → task |
| `round` | its number, its recipe (below) | `of` → review |
| `comment` | *body*, path, lines, state | `on` → review, `reply_to` → comment |

**Everything moves, rounds included** (Hakan, CR-422). A round is an item too, small, because it stores no diff: only
how to compute it (ATM-1071, built first on today's review store):
- the commits it covers (the task's own, never a plain range that would take in other tasks' commits), and for a
  `--file` or `--uncommitted` round a commit atm makes on no branch;
- the options that shape the output, under a recipe version.

The diff, and the diff between two rounds, are computed when shown and cached in the clone's common git folder, never
stored or committed. The commits a round names stay reachable under `refs/atm/rounds/…` (ATM-1071 decides whether
they ride on the data ref instead). So nothing of a review is left in the working tree, and sidedb needs no
attachments for diffs.

**Keys:** a task's key (`ATM-12`) is atm's field. ADR-009 keeps it: numbers are given locally. *(Round 4)* A clash
isn't a concurrent write (two tasks keyed alike are two items), so no merge rule sees it: after each pull, atm queries
the pulled tasks' keys, and the one with the higher item ID takes the next free number, a rule every clone applies
alike (the spike did this).

**The schema** *(round 4)*: sidedb keeps it in the database, versioned and synced. atm's schema is built from its JSON
Schemas (`crates/atm-common/schema/`), which stay the one source: the kinds and fields above, which fields are indexed
(the ones atm filters on: status, sprint, key, type, priority, worker) and which are searched (names, descriptions,
texts, bodies). A change to the data model is a **lens** from the version before (add, drop or rename a kind or a
field; convert a scalar), not a rewrite: items are translated as they are read, and a clone on an older atm keeps
working (the spike's §8). This replaces `atm db migrate`'s rewrites for projects on sidedb.

**Statuses** *(round 5, Hakan, CR-441)*: what a project can name is kept apart from what the rules key on.
- A status's **id is fixed** once it is made; its **label** is what a person sees and edits. Renaming a status changes
  its label and touches no task.
- A task's status holds the **id and its kind** together (`{id: "awaiting_user", kind: "review"}`), written in one
  change. The kind is one of atm's six, so a rule over kinds is the same in every project (§2.3).
- The statuses are **items** of the project, not part of the schema: adding one or changing a label is a change that
  syncs, not a new schema version.
- The same split holds for fields if projects ever define their own: the schema knows a fixed id, the name is data.
  atm has none today.
- Today's `meta.statuses` lets a project change an id, which this forbids: conversion (A8) keeps today's ids as the
  fixed ones, and `atm db init --meta-file` refuses a changed id on sidedb (a new label is the rename).

**Undo** *(round 4)*: every write is a commit in the item's history, with its author, time and the names of the
fields it changed. sidedb's `revert_item` restores a whole item, which would undo later changes to other fields too,
a concurrent one from another machine included, so it is kept for restoring an item deliberately, and `revert_to` for
a whole project from a past push. An undo of one change that keeps the later ones needs sidedb: a commit doesn't hold
the values it replaced, and nothing reads an item as it was at a commit (the spike's *What it changes* 3). Asked of
sidedb as SDB-IN-3; A13 waits for it (§6 question 9).

**Stats** *(round 4, CR-441)*: what is about one task (ready, blocked, its open comments) is derived on the task in
CEL and queried. What counts many tasks (a sprint's tasks by status, the project's) is counted by queries on indexed
fields when read: 1.6 ms for a sprint of 2,000 and 3.8 ms for 10,000 tasks in the spike. A count derived on the sprint
works, but makes every write to its tasks 400 times slower (175 ms in a sprint of 2,000), as the sprint is derived
again over all of them. And the link alone costs that: sidedb derives a linked item again with all its neighbors,
whatever it derives (132 ms a write under a sprint of 2,000, 0.14 ms with no link). So **a task names its sprint in an
indexed field, with no `in` link**, and counts come from the task's side: queries, or an event each task derives,
which sidedb counts (`event_counts`: the project's in 0.84 ms; a sprint's in 4 ms, grouped by atm), right across
clones. Counters kept on the sprint drift when two clones count the same change (the spike's sections 13 to 15).

**Where the work is** (§6 question 5): a task has one status, the same from every branch and worktree, as in a task
tracker like JIRA. Beside it, atm derives where the task's work is, from version control and never stored: its
commits (already recorded on the task), the branch they are on, its PR and whether it is merged into the base branch
(`/atm-push` records PRs), and the release that contains it. The card and the details show it, like JIRA's
development panel: "Done · on `fast-releases`, not in `main` yet". It replaces round 1's *done on `<branch>`*.

**Derived data and events** ([sidedb §2.5](sidedb-design.md#25-derived-data)). *(Round 4)* Most are CEL expressions
in the schema, so sidedb computes them after every write and merge, for the item and every item one link away, and
they can be queried:
- a task's **ready** and **blocked** (the spike's expression is in [its report](sidedb-0.1-spike.md#what-it-tried));
  a query of ready tasks takes under a millisecond at 10,000;
- a review's **open comments**, counted over its `on` links;
- the **events** today's stats, timeline and agents views are built from (`KindSchema::event`: a status change, a
  task done, a review decided), read with `Store::events` and counted per time bucket with `event_counts`.

What CEL can't do stays in atm, at read time: **overdue** (CEL has no clock) and **waiting-for** (it looks at a task's
dependencies' own derived fields, two hops away).

### 2.2 The parts (ADR-013)

- **The store:** a new `StoreKind`, `sidedb`, in the config (`store = sidedb`). *(Round 4)* sidedb names its databases,
  so the config names one (`store.database`, `atm` by default) rather than a ref; its ref is
  `refs/sidedb/db/<database>`, and its remote is sidedb's own setting (`git config sidedb.atm.remote`, `origin` by
  default). The `Store` trait's methods map onto queries and writes. Round 1's §7 inventory of where atm assumes `tasks.json` still holds,
  and is the first work (§5).
- **The review store:** a new kind, `reviews = sidedb`. Its comments, decisions and rounds' recipes merge like tasks,
  and there is no review folder. *(Round 4)* In the same database as the tasks when both are on sidedb: a review's
  `about` link and a task's derived open reviews need the two in one database, as links don't cross databases.
- **Chosen per project, and per store:** `store` and `reviews` are set separately in the project's config (ADR-013),
  so a project can keep its tasks on sidedb and its reviews as folders of files in the repository, or the other way
  round. Today's implementations (`json-git`, and the review folders) stay supported; they aren't retired by this
  design.
- **Who is on a task: owner, worker, heartbeat, and no lock** (Hakan, CR-422). As in a task tracker like JIRA, who
  has a task is part of the task, not a claim beside it:
  - **owner:** the person answerable for it (ADR-012's assignment);
  - **worker:** who is on it now, an agent session or the person;
  - **heartbeat:** when the worker was last seen, renewed by its commands. A worker not seen for a while is *idle*.

  These are fields that sync like any other. **They inform, they never refuse.** Locks have cost the most: a handover
  or a restarted session had to go to to do, in progress and through its review again to get a task working
  (ATM-974's cases 1 and 3, ATM-1020's examples). So:
  - `atm loop next` **skips** a task with a live worker other than itself: that is how two agents don't take one task.
  - Taking a task with a live worker on purpose (`atm task state … in_progress`, a new session of the same person, a
    handover) **takes it over** in one step: the worker changes, the handover is recorded in its history, and the old
    worker is told at its next command. Nothing has to be set back first.
  - **A person is never blocked** by an agent's worker field: their command becomes the worker.
  - **An idle worker** is shown as idle, and any session may pick the task up as above.
  - **Two takes while apart** (offline, or within a sync's minute) are a concurrent write on `worker`: the schema's rule
    on it keeps the earlier take (the worker is `{who, since}`; the smallest `since` wins, §2.3), and the other session
    sees at its next command that the worker isn't itself. Never waiting for the network (§6 question 4).
  - **What stays on the machine:** one code-changing agent per working copy (ADR-013 C2) and a session's current task
    (C3) are about this machine's folders, not the project. They stay local, as warnings with the other session named,
    not refusals.

  So the cross-machine `CoordinationService` of ADR-013 §4 (backends, tiers, domains) and the `claim` kind go. The
  model is ATM-974's to design with its review ownership; this design builds on it.
- **Sync, often and in the background** (Hakan, CR-422): no command waits for the network. *(Round 4)* The schedule
  is sidedb's: atm attaches its git transport with a `SyncPolicy` (`sync_through`), and sidedb keeps the schedule in
  the store, so two processes never sync at once. Every minute by default (`store.sync_interval`, the policy's
  interval), 5 s after a write, backing off to 15 minutes while the remote fails. sidedb starts no threads: a sync
  runs inside a call to the store. So:
  - **`atm service`** keeps a watch on each project on sidedb, on a thread of its own, which syncs when due and feeds
    the dashboard (below). That is the background sync.
  - **A command,** when no service runs, pushes its own write and pulls if a sync is due (`sync_if_due`), within the
    command's time.
  - **Offline,** writes stay local, and `SyncStatus` says when the last sync worked and what the remote said: the
    dashboard's sync line.
  - **`atm sync`** syncs at once (`Store::sync`), for a person who wants it now.
- **Where sidedb's file lives** *(round 4)*: where sidedb puts it, `.git/sidedb/<hash of the name>/`, in the clone's
  common git folder, shared by every worktree, never in the working tree or committed. Its name and format are
  sidedb's and not an API, so atm never opens it but through sidedb.
- **The change feed** *(round 4)*: `Store::changes(after a cursor)` and `watch` say which items changed, from this
  process, another or a pull, in under 100 ms. They replace the file watchers (`Store::subscribe`), the `ETag`s built
  from file stamps (`Store::stamp`; the cursor is the version) and the dashboard's 5-second polling: the service
  pushes the changes to the page (§5's A9). Each agent's review watch is a store of its own on the feed: 20 idle
  watchers together used about 0.5% of a core on Windows and 11 MB each, and saw a write within 100 ms (CR-441).
- **Who wrote it** *(round 4)*: sidedb records the clone's git user unless told otherwise, so atm opens its stores
  `with_author` the actor it resolves (an agent's session or the person). Like `created_by` today, it is a claim, not
  proof.
- **In atm's processes** *(round 4)*: sidedb is synchronous, and a store can be moved to a thread but not shared by
  two. atm-api holds one store per project behind a mutex, called through `spawn_blocking`, with the watch on a store
  of its own; another process's writes wait up to 5 s for a transaction. The spike's server did 200 requests in 20 ms
  this way. Every call blocks, a sync too, so a sync runs where no one waits for it: in the service's watch, or a
  command's `sync_if_due` only when no service runs (0.8 s on Windows when a push is due); `atm sync` waits on purpose.
  Four agents' processes writing one task 50 times each lost none of their 200 writes (CR-441).
- **What stays outside:** the project's folder (`config`, README, logo), workspaces (the user's state folder), and
  version control.

### 2.3 What the rules see

atm-lib's rules work on `ProjectRecord` and `ChangeData` today, assembled by the store. The adapter assembles them
from sidedb's index and the documents the rule touches, so atm-lib's rules don't change in the first steps. Making
rules ask for only what they need (one task, not the whole record) is later work that the index makes possible.

**Concurrent writes** ([sidedb §3.3](sidedb-design.md#33-concurrent-writes-found)) go through ADR-012 §6's rules: a
status changed to two different statuses, or a field the rules can't resolve, becomes a `conflicts` entry on the task
for a person. Anything a rule resolves (a later `done` over `in_progress`, say) is written as the rule's value. The
value Loro kept is never taken as the answer: it is arbitrary (in the spike it kept `in_progress` in one run and
`done` in the next).

*(Round 5)* sidedb drops `Hook` (its ADR-005 §5, b1b4a74; the spike used its `resolve`). The rules are **resolve
rules in the schema**: `Lens::resolve(kind, field, expression)`, a CEL expression reading the item and the concurrent
values, in one sorted order (no "ours" and "theirs"). What sidedb promised (CR-441):
- **Written, not worked out on reading.** The rule runs in the sync that finds the clash, and its choice is written as
  that replica's change in the same transaction, then pushed. Every replica reads the written value whatever rules it
  holds. Two replicas resolving at once write the same value, which is no clash.
- **Versioned with the schema,** which syncs: a replica uses the rule of the version it opens at. Two replicas whose
  rules differ may write different values; a clash between two resolutions is never resolved again, so the merge's
  pick stands and it is reported.
- **A rule can decline:** null leaves the merge's pick and reports the clash as unsettled. It chooses only among the
  values written. A field with no rule: every clash on it is unsettled.
- **Unsettled clashes reach atm from the change feed,** as `Update::Clash` at its cursor, whichever sync found them
  (sidedb's schedule, another process). Each carries the item, the field and the commits that wrote each value, so
  atm keys its `conflicts` entry by them, and two replicas reporting one clash make one entry.

atm's rules, built with its schema:
- **`status`:** the further kind along wins (todo, active, review, done), read from the values' kinds, so the
  expression is the same in every project and never changes with its statuses. Two statuses of one kind, or done
  against skipped, give null: a `conflicts` entry for a person.
- **`worker`:** the earliest `since` wins (§2.2).
- **Every other single-value field** (name, type, priority, sprint): no rule, so the clash is unsettled and becomes a
  `conflicts` entry; the merge's pick, the same on every replica (the spike's `name`), shows until a person settles it.
  Text and lists (a description, notes) merge and never clash.

atm reads `Update::Clash` where it reads the feed (§2.2's watches and the service), and writes the entries.

## 3. Carried over from round 1

### 3.1 The ref

*(Round 4)* sidedb settles it: its ref is `refs/sidedb/db/<name>`, a custom ref, as recommended here.

| | A custom ref (`refs/sidedb/db/atm`), recommended | A branch (`refs/heads/atm-data`) |
|---|---|---|
| CI | not run: workflows trigger on branches and tags | runs on every push here (ADR-015) |
| Pull requests and branch rules | none apply | rules with wildcards apply |
| Fetched by a plain `git fetch` | no: atm fetches it | yes |
| Hosts that refuse it | some (as ADR-012 met for `refs/atm/people/*`) | none |
| Protected from a force-push on GitHub | no: rulesets target branches and tags | yes |

### 3.2 Branches and worktrees

Every worktree of a clone shares the ref and the local store, so all of them see one state, and a task's status no
longer follows its branch (round 1's §3.3). Where its work is, on which branch and whether merged, is shown beside the
status (§2.1, §6's question 5).

### 3.3 Migration

`atm db convert --to sidedb` reads the JSON store, the review folders and the live claims (each becoming its task's worker), and writes them as items, under
the locks. The archive's tasks become items like any other. It sets `store = sidedb` and `reviews = sidedb`, removes the
task files from the tree, commits, and pushes the ref. `--to json-git` writes everything back. The ref stays on the
remote, so going back loses nothing. A stale clone meeting a converted project fetches the ref and merges what it
hadn't pushed, once.

### 3.4 Security

For `docs/security-architecture.md`, beside what sidedb's own design keeps
([sidedb §5](sidedb-design.md#5-security)):
- **A new place data comes from:** the remote's data ref, written by anyone with push rights, without a pull request
  anyone reviews. Item text stays data, not commands, as task text is today, for agents and the dashboard alike.
- **The rounds' refs** (ATM-1071) are another: what a round shows is computed from commits they keep.
- **No item text in commit messages** atm writes to the ref.
- **The new dependencies:** `sidedb`, `loro` and `rusqlite` (bundled SQLite), through `cargo deny`. *(Round 4)* With
  them come `cel` (pinned exactly, its optional features off) and its parser, `antlr4rust`.
- **CI:** neither ref triggers anything.
- *(Round 4)* **What sidedb checks for us:** each document a pull brings is checked (size, header, checksum, the item
  it claims to be) before it is imported, and a bad one is refused and reported, never merged. It runs git with fixed
  arguments, no prompt, and `--no-verify` on its pushes, so the user's git hooks don't run on the data ref.
- *(Round 4)* **The author is a claim** (§2.2), as `created_by` is today: anyone with push rights can write any name.
- *(Round 4)* **Expressions in the schema** are CEL, which sidedb bounds (size, nesting, steps) and checks when a
  schema is set. The schema travels with the data, so a schema a pull brings is data too: sidedb refuses an
  expression over its limits, and atm builds its own schema rather than taking the remote's.

## 4. Where atm is wired to today's stores

Round 1's §7 still holds for the task store: the `Store` trait where it says files (`sizes`, `stamp`, `subscribe`,
`working_copies`, `read_coordination`, `raw`), eleven atm-lib files reaching into `atm_db::jsongit` (the project folder,
model rules kept there, the merge driver), and atm-lib naming the files (`atm vcs commit`, review keys, the base
branch's tasks, the watchers, membership). The review store and the claims store add their own:
- **The review store:** `ReviewStore` reads and writes a review's folder of files. Its comments, decisions and rounds
  move into items, each round as its recipe (ATM-1071).
- **Claims:** `atm_db::claims` is reached through the JSON store (`read_coordination`). It splits into the task's
  worker and heartbeat, read through the `Store`, and a local record of working copies and sessions (§2.2, A2c).
- **Archiving:** `atm db archive`, `unarchive`, the archive hint (`suggest.archive`), `Store::sizes`, the dashboard's
  archived view and its footer notice. On sidedb, these become a list filter on done tasks. *(Round 4)* No
  `atm db compact` either: sidedb trims an item's history itself at a push, once its document passes 1 MiB
  (`SyncLimits::history_bytes`), and never before every clone seen within 90 days has it.
- **Watching and versions** *(round 4)*: `Store::subscribe` and `Store::stamp`, the file watchers and the `ETag`s
  built from file stamps become the change feed and its cursor (§2.2).

## 5. Implementation, in order

Step 1, the spike (ATM-1065), is done: [its report](item-store-spike.md) says go. sidedb's own tasks, S1 to S11, are
in [its design](sidedb-design.md#72-the-tasks-s1-to-s11) and go into its repository's task list. This section is
atm's: the tasks created here once this plan is approved, through `/atm-create-tasks`. Each is green on its own.

### 5.1 atm's tasks (A0 to A12)

A0 comes first (Hakan, CR-422); A1 and A2 can start beside it; A3 onwards need sidedb's 0.1 (S11). *(Round 4)*
sidedb 0.1.0 is out (S11 done), and ATM-1108 checked it, so A3 onwards wait only for atm's own tasks before them. The
tasks exist now: A1 is ATM-1076, A2a to A2d ATM-1077 to ATM-1080, and A3 to A12 ATM-1081 to ATM-1090. The rows this
round changes are marked, and A13 is new.

| | Task | What it is | Done when | After |
|---|---|---|---|---|
| A0 | **sidedb's repository, bootstrapped** (ATM-1066) | create `solo-swe/sidedb` (public, Apache-2.0) and bootstrap it with [sidedb's design](sidedb-design.md): the design as its first document, its README pointing to it, and S1 to S11 as its own task list; publish a placeholder `sidedb` 0.0.0 on crates.io to hold the name (an empty library, its README saying what it will be) | the repository exists with the design and its tasks, and `sidedb` 0.0.0 is on crates.io; creating the repository and publishing are the user's to approve | ATM-1065 |
| A1 | **The ADR** (ATM-1076) | ADR-017, recording §7 with both spikes' findings | approved by the user | ATM-1065, ATM-1108 |
| A2 | **The JSON store's leaks closed** (§4), no behavior change, in four tasks | **A2a** the `Store` trait without its file methods (`sizes`, `stamp`, `subscribe`, `working_copies`, `read_coordination`, `raw`); **A2b** atm-lib off `atm_db::jsongit` (the eleven files: the project folder, the model rules kept there, the merge driver); **A2c** today's claims split as ATM-974 designs them: the worker and its heartbeat read through the `Store`, the working copy and the session's current task a local record of their own; **A2d** `ReviewStore` without its folder in its API | each: every suite green, nothing a user sees changed | A1 |
| A3 | **The task store on sidedb** (ATM-1081) *(round 4: grows)* | `store = sidedb` (`store.database`, §2.2); the schema built from atm's JSON Schemas, with its indexed and searched fields, and ready, blocked, open comments and the events as CEL (§2.1); the `Store` trait mapped onto queries and writes; stores opened `with_author` atm's actor; `ProjectRecord` assembled from the index and the documents a rule touches (§2.3); *where the work is* derived for each task (§2.1); unit tests on `Store::in_memory` | the CLI suite passes on a project with `store = sidedb`; a task's branch, PR, merge and release come out right before and after its PR merges; ready tasks come from a query | A2a, A2b |
| A4 | **Sync, `atm sync`, and the merge's rules** (ATM-1082) *(round 4: shrinks)* | sidedb's schedule attached (`sync_through`, `store.sync_interval` as its interval), run by the service's watch and by commands' `sync_if_due` (§2.2), not a scheduler of atm's; `atm sync` at once; the rules as the schema's resolve rules, and the `conflicts` entries from the feed's unsettled clashes (§2.3, round 5); ADR-009's renumbering after a pull (§2.1) | two clones' concurrent changes merge as ADR-012 §6 says, in the remote harness; a change made on one machine is seen on the other within the interval, with no command run there; offline, commands go on and the change goes out once back | A3 |
| A5 | **The archive's commands mapped** (ATM-1083) *(round 4: shrinks)* | `atm db archive` and `unarchive` say a project on sidedb needs none; `suggest.archive` gone; no `atm db compact`, as sidedb trims itself (§4) | no archive file for a project on sidedb | A3 |
| A6 | **The review store on sidedb** | `reviews = sidedb`: comments, decisions and rounds' recipes as items, no review folder (§2.1); the folders kept as the other choice (§2.2) | the review suites pass on sidedb and on folders; two machines' comments on one review both kept | A2d, A3, ATM-1071 |
| A7 | **Owner, worker and heartbeat on sidedb** | the task's fields, synced (§6 question 4); taking over in one step; two takes made apart kept by time (§2.2) | a loop on a second machine skips a task worked on the first, after a sync; a new session or a person takes a task over with one command; takes made on two machines while offline are resolved at the next sync | A2c, A4, ATM-974 |
| A8 | **`atm db convert`, both ways** | §3.3: JSON store, review folders and live claims (as workers) to sidedb and back, under the locks; a stale clone meeting a converted project | this repository converted there and back with nothing lost (a test on a copy of it) | A5, A6, A7 |
| A9 | **The dashboard** (ATM-1087) *(round 4: grows)* | the worktree view without per-copy tasks, the sync line from `SyncStatus`, conflicts shown, no archive view (§4), where each task's work is on its card and in its details (§2.1); **the change feed** in place of polling and file `ETag`s: the service pushes what changed, and the page applies it in place (§2.2, and the review page's live updates, CR-440 §3.3); search from sidedb's index | e2e specs for each, an update from another process shown without a reload, and the app's view checked by hand, with screenshots | A4 |
| A10 | **The skills and the agents' docs** | `docs/agent/` and the skills for `atm sync` and sidedb; the agent sandbox run | the sandbox passes | A8 |
| A11 | **Security, the dependencies and the platforms** (ATM-1089) *(round 4: grows)* | `docs/security-architecture.md` (§3.4); `sidedb`, `loro`, `rusqlite` and `cel` through `cargo deny`; atm's own encoding fixtures; the store run on macOS and Windows (the spike ran on Linux and the Windows VM only), and git's cost there measured on a project of this size | the security checks pass, with the new invariants and their checks; the CLI suite on sidedb passes on the three systems | A3 |
| A12 | **The benchmark, and the default** (ATM-1090) | 1,000, 10,000 and 50,000 tasks against the JSON store's, through git (`tests/scripts/bench.mjs`), on Linux and Windows; its numbers feed ATM-1073's analysis of the default (§6 question 8) | the numbers in `docs/` | A8 |
| A13 | **A task's history and undo** (ATM-1120) *(round 4: new)* | a task's history in its details (who changed what, when) from `Store::history`; `atm task undo <id>` and an Undo on the dashboard for the last change, through sidedb's undo of one commit (§2.1, §6 question 9) | undo of a rename keeps a later status change; the history shows an agent's and a person's changes by their names | A3, sidedb's undo |

### 5.2 The order

```mermaid
flowchart LR
  SP["ATM-1065<br/>the spike, done"] --> R["A0, ATM-1066<br/>solo-swe/sidedb, sidedb 0.0.0"]
  SP --> A1[A1 ADR]
  R --> SD["sidedb's S1 to S11<br/>(its own repository)"] --> V["sidedb 0.1, released"]
  V --> EV["ATM-1108<br/>0.1 checked, second spike"] --> A1
  A1 --> A2[A2a to A2d<br/>leaks closed]
  A2 & V --> A3[A3 task store]
  A3 --> A4[A4 sync, rules] --> A7[A7 owner, worker]
  OW["ATM-974<br/>owner, worker, no lock"] --> A7
  A3 --> A5[A5 archive] & A6[A6 reviews] & A11[A11 security]
  RR["ATM-1071<br/>rounds as recipes"] --> A6
  A4 --> A9[A9 dashboard]
  A5 & A6 & A7 --> A8[A8 convert] --> A10[A10 skills] & A12[A12 benchmark, default]
  A3 --> A13[A13 history, undo]
```

**ATM-1067** (atm on sidedb from crates.io) planned what §5.1 now plans, with §6's atm questions. This plan replaces
its task list. §6's questions are settled in A1's ADR, so ATM-1067 is skipped once this plan is approved.

### 5.3 With the user

- **Creating `solo-swe/sidedb` and publishing its placeholder** (A0, ATM-1066), and **publishing 0.1** (sidedb's S11):
  the user's to approve.
- **§6's questions** are all settled; A1's ADR records them.
- **Filing sidedb's issues** (question 10): done on the user's word (CR-441), as SDB-IN-1 and SDB-IN-2.
- **The default for new projects** (question 8): ATM-1073's analysis, reviewed with the user, after A12.

## 6. Open questions for review

sidedb's own (its name, one document per item, the index) are settled, in
[its design's decisions](sidedb-design.md#8-decisions).

4. **Claims:** settled (Hakan, CR-422): no claims. A task carries its owner, its worker and the worker's heartbeat,
   synced like its other fields and never needing the network. They inform and never refuse: a loop skips a task with
   a live worker, and a handover, a new session or a person takes it over in one step. Two takes made apart are
   resolved at the next sync. What is about one machine (its working copies, a session's current task) stays local, as
   warnings (§2.2). ATM-974 designs the model.
5. **Status and branches:** settled (Hakan, CR-422), as a task tracker like JIRA does it: **one status per task,
   done everywhere at once**, and **where its work is** shown beside it, never as a second status (§2.1's *Where the
   work is*). Whether done must wait for the merge is a workflow rule a project can choose (ATM-974's case 4,
   workflows a project defines), not the data model.
6. **The signal ref** (ADR-012 §5.2): settled (Hakan, CR-422): it is the `json-git` store's implementation detail,
   not a coordination backend and not an API. sidedb needs none: its data ref, synced every minute, carries each
   task's worker.
   What the rules read is one fact any store gives ("someone else is working on this task"): the task's worker and
   heartbeat (ADR-017 §4), which `json-git` fills from the signals it fetched. ADR-012 §5.2's note and ADR-013 §4's
   say so (ATM-1072).
7. **Rounds' diffs:** settled (Hakan, CR-422): not stored at all. A round stores how to compute its diff, and the diff
   is cached locally (§2.1, ATM-1071).
8. **The default:** settled (Hakan, 2026-12-15): decided once the integration is done, with an analysis (ATM-1073:
   A12's benchmark, real concurrent merges, a sprint of dogfooding, the three platforms, hosts that refuse custom
   refs). If it finds no issues, new projects get sidedb by default.

9. **Undo** *(round 4)*: settled (Hakan, CR-441): an undo that keeps later changes is asked of sidedb
   (SDB-IN-3, `Store::undo(item, commit)`), and A13 follows it in this plan.
10. **sidedb's Windows costs** *(round 4)*: settled (Hakan, CR-441): filed in its inbox
    ([the spike's report](sidedb-0.1-spike.md#for-sidedb)): SDB-IN-1, a push writing one pack rather than a loose
    object per item (57 s for a first push of 10,000 on Windows, the objects in 0.17 s as a pack), and SDB-IN-2,
    small pushes starting fewer git processes (0.8 s for one change there).
11. **The merge's rules without `Hook`** *(round 5)*: settled (Hakan and sidedb, CR-441). Resolve rules in the schema,
    written by the sync that finds the clash, null to decline, unsettled clashes from the change feed keyed by their
    commits (§2.3). Statuses have fixed ids and carry their kind, so atm's rule ranks kinds and serves every project
    (§2.1's *Statuses*).

The numbers are kept from the questions' first list (1 to 3 were sidedb's), so replies in CR-414 and CR-422 still
point at the right one.

## 7. What the ADR records

- atm's task store and review store as ADR-013 parts implemented on sidedb, chosen per project and per store, today's
  implementations kept.
- No claims and no cross-machine coordination service: a task's owner, worker and heartbeat, which inform and never
  lock; working copies and sessions local (ATM-974's model; it replaces ADR-013 §4).
- ADR-012 §6's merge classes kept, by atm's rules over the concurrent writes sidedb reports.
- No archive for projects on sidedb: history trimmed instead.
- Review rounds as recipes, never stored diffs (ATM-1071).
- sidedb's encoding policy, as atm's dependency on it ([sidedb §4.3](sidedb-design.md#43-encoding)).
- *(Round 4)* sidedb's layout: the database `atm`, its ref `refs/sidedb/db/atm`, its local store where sidedb keeps it.
- *(Round 4)* Sync by sidedb's schedule, run by the service's watch and by commands, with no scheduler of atm's.
- *(Round 4)* atm's schema built from its JSON Schemas, derived data in CEL where it can be, and data-model changes as
  lenses, so machines on different atm versions work together.
- *(Round 4)* The change feed in place of file watchers, file `ETag`s and polling.
- *(Round 4)* Writes carry atm's actor as their author, a claim as today.
- *(Round 5)* ADR-012 §6's merge classes as resolve rules in atm's schema (status by kind, worker by time), the rest
  as `conflicts` entries from the change feed.
- *(Round 5)* Statuses with fixed ids and a kind on every task's status; a project names them, the rules read kinds.
