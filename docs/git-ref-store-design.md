# Design: sidedb, an item store synced with Loro over git, for atm's tasks, reviews and claims (ATM-1061)

- **Status:** draft for review with Hakan, 2026-12-15, round 3: §9 is the task plan the spike leads to (ATM-1065,
  [its report](item-store-spike.md)), and the store is named **sidedb** (Hakan, CR-422; §10's first question).
  Round 1 put tasks on a git ref as JSON files. In round 2, Hakan's comment in CR-414 widened it: a data store for arbitrary items, a public crate of its own others can use, with a data
  model (items, IDs, key/value data, links, a search index, push/pull/merge sync with Loro, derived data on update and
  merge) that serves atm's task store, review store and claims, and makes archiving unnecessary.
- **From:** ATM-IN-56: task data kept in git but never in the working tree, the default for new projects if it works
  well.
- **Builds on:** [ADR-013](adr/ADR-013-stores-addresses-and-config.md), where a project is its parts (its store, its
  reviews, its version control), opened by scheme from its `ProjectConfig`.
  [ADR-012](adr/ADR-012-atm-changes-for-multi-user-workflows.md) §5–6 covers sync and its merge classes.
  [ADR-009](adr/ADR-009-task-keys-plain-from-creation.md) covers numbers that clash in a merge.
- **Needs an ADR:** yes, unlike round 1. A new crate, a new dependency (Loro), and three stores moving onto it change
  ADR-013's parts and ADR-012's merge. §11 lists the decisions it would record.

## 1. Summary

Two layers:

1. **sidedb, an item store in a crate of its own** (the name: §10's first question, settled). It knows
   nothing about tasks:
   - **Items:** each has an ID, a kind, key/value fields and links to other items.
   - **History and merging:** each item is a Loro document, so its history is kept and two replicas' changes merge.
   - **Querying:** a local index answers lists, filters, link lookups and full-text search without loading every item.
   - **Derived data:** the application's own rules compute it after every change and every merge, never stored in the
     documents.
   - **Sync:** push, pull and merge through a transport. A git ref is the first transport. A folder is the second, for
     tests and for replicas sharing a disk.
2. **atm on it:** an adapter maps the project's tasks, sprints, releases, meta, inbox, reviews and claims to kinds of
   items. It implements ADR-013's store, review store and coordination parts over sidedb, behind the traits
   they already have.

```mermaid
flowchart TB
  subgraph atm["atm"]
    L[atm-lib rules] --> A[adapter: Store, ReviewStore, claims]
  end
  subgraph crate["sidedb (a crate of its own)"]
    A --> S[Store API: get, put, query, link, search]
    S --> D[(items: one Loro document each)]
    S --> I[(local index: fields, links, text, derived)]
    S --> Y[sync: push, pull, merge]
    Y --> T1[transport: git ref]
    Y --> T2[transport: folder]
  end
  T1 -- "git push / fetch refs/atm/data" --> O[(remote)]
```

What it changes for users, beyond round 1's (no task files in commits, one status in every worktree, sharing without
a PR):
- **No archive.** Finished tasks stay where they are. Lists come from the index, and a command loads only the items it
  needs, so 50,000 done tasks cost what their index rows cost.
- **Two people editing one description both keep their edits.** A description is Loro text, merged character by
  character.
- **Reviews and claims sync like tasks.** A claim made on one machine is seen on another after a sync, so two machines
  can't take the same task (today claims are per clone).
- **Every item's history,** by whom and when, from its document.

What it costs:
- **A new dependency at the core of atm's data:** `loro` (MIT), whose binary encoding has no stated compatibility
  promise across 1.x (§4.3).
- **The data isn't readable with plain git tools any more** (round 1's JSON files were): atm reads it, and exports it
  as JSON (§4.4).
- **A larger build than round 1:** a crate, an index, three stores moved, conversion.

## 2. The data model

### 2.1 Item

| Part | What | In the Loro document as |
|---|---|---|
| `id` | a UUID v7: unique without coordination, ordered by creation | the document's identity (its file name in the transport) |
| `kind` | the application's name for what it is (`task`, `review`, `claim`) | a field set once at creation, never changed |
| `fields` | key → value | a map, one entry per field |
| `links` | typed edges to other items: `(rel, target, attributes)` | a map of link ID → link, so two replicas adding links both keep theirs |
| history | who changed what, when | Loro's changes: peer, Lamport clock, dependencies, timestamp, message |

**Values,** by the field's type in the kind's schema (§2.3):
- **scalar:** a string, number, boolean, null, or a JSON object kept whole. Last writer wins (Loro's map).
- **text:** Loro text. Concurrent edits merge character by character (Fugue).
- **list:** a Loro list, for an ordered field both sides append to (notes).
- **counter:** a Loro counter, for something both sides increment.

An item is never deleted from history. Deleting is a `deleted` field (a tombstone) the index leaves out of lists, so a
deletion merges like any other change.

### 2.2 IDs and keys

The item ID is the crate's. A human key (`ATM-12`) is the application's: a field, with its uniqueness the
application's rule. atm keeps ADR-009's: numbers are given locally, and a clash found in a merge is renumbered by the
derived-data hook (§2.5), on the side that isn't the remote's.

### 2.3 Kinds and schemas

The application registers each kind:
- its fields, each with a type (§2.1) and whether it's indexed or searched;
- its link relations, and what a link may point to;
- its rules: validation before a write, and the derived-data hook (§2.5).

The crate validates writes against the schema. An unknown field from a newer version is kept and carried through,
never dropped, so an older atm doesn't erase a newer one's data.

### 2.4 The index

A local index per replica, never synced. It's rebuilt from the documents whenever it's missing or its version is
older. It holds:
- each item's kind, its indexed fields and its tombstone, for lists and filters (`kind = task and status in (todo,
  in_progress) and sprint = S`);
- links both ways, so "what depends on ATM-12" or "the comments of CR-7" is one lookup;
- full-text search over the searched fields;
- the derived data (§2.5);
- each document's version, so a sync updates only what changed.

Recommended: **SQLite** through `rusqlite` with its bundled SQLite and FTS5. It's one file, it has queries, and it is
used in many Rust projects. The alternatives (tantivy for search plus our own tables, or an index of our own) are §10's
third question.

### 2.5 Derived data

The application's hook runs after every local write and after every merge, for each item that changed and the items
linked to it. It writes into the index, never into the documents, because derived data is a function of the data and
must never conflict. There are three levels:

1. **An item's derived fields:**
   - a task's kind of status, ready or blocked (from its dependencies' statuses, through links), waiting-for, overdue;
   - a review's open comments.
2. **Events,** one row each in the index's `events` table: `(time, item, kind, actor, what)`. They are the facts that
   timelines and statistics are built from: a task created, started, claimed, blocked, sent for review, done; a review
   opened, commented, decided; an inbox item added or injected. The hook emits them from what changed.
3. **Aggregates over many items,** kept up to date as events arrive, or queried from the events table with its
   indexes (by time, item, actor, kind):
   - **project statistics:** throughput, cycle and lead times, the burndown and burnup, a sprint's counts and
     progress (today's stats route);
   - **the project timeline:** what happened, by day and by sprint (today's timeline route);
   - **the agent timeline:** each agent's and person's sessions and what they did (today's agents view);
   - **the workspace's** over all its projects, by the same queries across their index files.

**Events come from the data, not from Loro's history.** Loro's history is trimmed (§4.2), and an index is rebuilt
from the documents whenever it's missing. A timeline read from the change log would lose its past at the first trim,
and every replica would show a different past. So everything a timeline needs is kept in the items themselves, as atm
keeps it today: a status's time and actor, a task's notes, a review's rounds. The hook turns that into events, and a
rebuilt index has the same events on every replica.

Each aggregate is the application's, registered like a kind. The crate gives the event table, the incremental hook,
and a query over time windows and buckets, which is what today's stats and timeline routes compute in memory.

A merge's hook also gets the merge's **concurrent writes** (§3.3), so the application can turn them into what ADR-012
§6 calls "needs a person": for atm, a `conflicts` entry on the task, written as a normal change, which the dashboard
shows.

## 3. Sync

### 3.1 Push, pull, merge

A replica keeps every item's document locally (§4.1). Sync with a transport is:

1. **Pull:** ask the transport for its items' versions (version vectors), fetch the updates for every item whose
   remote version has changes this replica lacks, and import them. Loro's import is idempotent and order-independent,
   so a repeated or reordered pull converges.
2. **Merge:** importing *is* the merge: no three-way base and no merge driver. The crate then works out the concurrent
   writes (§3.3), runs the derived-data hook, and updates the index.
3. **Push:** send every item whose local version has changes the remote lacks.

### 3.2 The git-ref transport

Round 1's choices stand for the ref (§2.2 of round 1, kept in §6.1 below): `refs/atm/data`, outside `refs/heads/`, so
CI and branch rules don't apply, configurable for hosts that refuse custom refs.

- **The ref's tree:** one blob per item, each a Loro snapshot of that item, in fan-out folders:
  `items/<the ID's last two hex digits>/<id>.loro`. There is also `store.json`, holding the store's format version,
  its fan-out, the encoding's Loro version and the replicas' last known versions (§4.2).
  - **Why a fan-out:** a commit rewrites every tree on the path to each changed blob. A flat `items/` tree of 50,000
    entries is about 3 MB, rewritten on every change. With 256 folders, a change rewrites the root's 256 entries and
    one folder's roughly 200, a few KB.
  - **Why the last digits:** a UUID v7 begins with its timestamp, so its first digits would put each period's items
    in one folder. Its last 12 hex digits are random, so the last two spread items evenly without hashing, and anyone
    can tell an item's folder from its ID.
  - **Why two digits (256 folders), not three (4,096):** 256 keeps folders to a few hundred entries up to about
    100,000 items, and a commit's root tree small. A store expected to grow far past that sets three in `store.json`
    when it's created; changing it later rewrites the tree once.
  - **Alternatives:** one blob per kind (any change rewrites a large blob), or update blobs appended per change and
    compacted (smaller writes, more objects). Measure before choosing either over snapshots.
- **Pulling:**
  - `git fetch <remote> +refs/atm/data:refs/atm/remotes/<remote>/data`.
  - git's tree diff between the last merged commit and the fetched one names the items that changed there, so only
    those blobs are read and imported.
- **Pushing:**
  - The changed items' snapshots are written as blobs, then the trees.
  - The commit's parents are the local data commit and, after a pull, the remote's.
  - The ref moves by compare-and-set under the clone's data lock (round 1 §2.4), then `git push`, never forced. A
    rejection means pull and push again.
- **Who:** a commit's author is the person atm runs for, and its message names the command and the session, never
  item text.

A snapshot per item rewrites that item's whole blob on every change. git's deltas keep the pack small, and an item is
kilobytes. Storing updates as separate blobs and compacting them now and then is the alternative if measuring shows a
need.

### 3.3 Concurrent writes, found

Loro's map keeps one value when two replicas wrote the same key concurrently, and says nothing about it. It does expose
the history: each change's peer, Lamport clock and dependencies, and the version before and after an import. After a
pull, for each imported item:
- take the version this replica had (`before`) and the remote's (`theirs`);
- the changes in `theirs` but not in `before`, and those in `before` but not in `theirs`, are the two concurrent sides;
- a field written on both sides is a concurrent write: `(item, field, our value, their value, the kept value, who)`.

The derived-data hook gets this list (§2.5). Text and lists have none of these: they merge. For atm the rules stay
ADR-012 §6's. A status changed to two different statuses, or a field the rules can't resolve, becomes a conflict entry
for a person. Anything a rule resolves (a later `done` over `in_progress`, say) is written as the rule's value.

This is the part of the design with the most risk. Its first task (§9) is a spike that proves it on real Loro
documents before anything else is built on it.

### 3.4 Peers

A Loro peer ID is a random 64-bit number. Two writers sharing one corrupts a document. Each atm process that writes
takes a fresh random peer ID: never stored, never shared. Many short-lived peers make each document's version vector
longer, which history trimming (§4.2) shortens.

## 4. Storage and keeping it small

### 4.1 Local

Where a replica keeps its documents between commands, in the clone's common dir (shared by every worktree):

| | A. One file per item | B. A file per item plus an update log | C. In the index's SQLite file (proposed) | D. No local copy: git's objects only |
|---|---|---|---|---|
| What | `items/<fan-out>/<id>.loro`, a snapshot, replaced whole on each change | the snapshot, plus each change appended to `<id>.log`, folded in now and then | a table `items(id, kind, version, snapshot)` and a table of pending updates, beside the index's tables | each command reads the item's blob from the ref with `git cat-file` |
| A write | write a temp file, then rename it; one file sync per item | an append; cheap | one transaction: documents and index together, any number of items | blobs, trees, a commit: several git processes |
| A change to several items (a sprint closed, a merge) | several files: a crash can leave some written | the same | atomic | atomic (one commit) |
| The index and the documents agreeing | two places, made to agree after a crash | the same | always: one transaction | the index rebuilt from the ref |
| 50,000 items | 50,000 files: slow to list and scan on Windows (NTFS, antivirus on every small file) | 100,000 files | one file | git's pack |
| Readable from the shell | `sidedb export` either way | the same | the same, or `sqlite3` | `git cat-file`, still Loro |
| New dependency | none | none | none beyond the index's (SQLite, §2.4) | none |

**Proposed: C.** Documents, pending updates and the index live in one SQLite file, `.git/atm/items.sqlite`. A command
reads only the rows it needs, and a write is one transaction that also updates the index, so the two can never
disagree. Files per item (A, B) cost the most on Windows, which is where atm's process and file costs already hurt.
D makes every command pay for git processes, and atm runs many short commands.

- **The ref is still the record:** the SQLite file is a cache of it plus the changes not yet committed to the ref.
  Each write commits to the local ref (round 1 §2.4) after its transaction, so the cache can always be rebuilt from
  the ref.
- **Outside git** (another application using the crate), the same SQLite file is the replica and the folder
  transport is what replicas share.

### 4.2 No archive: history trimmed instead

- **Lists never read every item:** they read the index. A command loads the documents it touches. So the number of
  finished tasks no longer slows anything, and archiving's reason is gone.
- **What still grows is history,** per item. Loro's shallow snapshot keeps an item's current state and its history
  after a version F, and drops what's before.
- **The catch:** a replica whose unsynced edits are anchored before F can never merge them afterwards.
- **So the store trims an item only:**
  - behind every replica's last known version: `store.json` records each replica's version at its last push;
  - and only when an item's history is large (by default over 1 MB), or by `atm db compact`;
  - a replica not seen for a long time (90 days by default) is dropped from that record, which is said when it
    happens.
- In atm's data this should be rare: most items are small and settle once done.

### 4.3 Encoding

Loro's docs state no promise that 1.x stays able to read what an earlier 1.x wrote. So:
- **Pinned:** `loro` at an exact version in `Cargo.lock`, upgraded on purpose, never by a Dependabot minor bump alone.
- **Fixtures:** documents written by each pinned version are kept as test fixtures. Every upgrade must read them, and
  CI checks it.
- **Recorded:** `store.json` records the Loro version that wrote the store. An atm that finds a newer one refuses to
  write, says to upgrade, and still reads.

### 4.4 Readable without Loro

`sidedb export --json` (and `atm db export`) writes every item as JSON: its fields, links and history summary. It's
the way out, the input for debugging, and what `atm doctor` checks against the schema.

## 5. atm on sidedb

### 5.1 The kinds

| Kind | Fields (text in italics) | Links |
|---|---|---|
| `project` | key, name, vocabularies, workflow, components, review modes, repository | none |
| `sprint` | name, goal, release, due, state, order | none |
| `release` | name, state, PRs | none |
| `task` | key, name, *description*, status, type, priority, labels, files, sprint, review mode, `with`, timestamps, notes (a list) | `depends_on` → task (another project's too, ADR-007), `in` → sprint, `from` → inbox item |
| `inbox_item` | key, *text*, state, replies (a list) | `became` → task |
| `review` | key, title, state, decision, rounds' metadata | `about` → task |
| `comment` | *body*, path, lines, state | `on` → review, `reply_to` → comment |
| `claim` | agent, branch, worktree, lease until | `of` → task |

**Everything moves, rounds included** (Hakan, CR-422). A round is an item too, small, because it stores no diff: only
how to compute it (ATM-1071, built first on today's review store):
- the commits it covers (the task's own, never a plain range that would take in other tasks' commits), and for a
  `--file` or `--uncommitted` round a commit atm makes on no branch;
- the options that shape the output, under a recipe version.

The diff, and the diff between two rounds, are computed when shown and cached in the clone's common git folder, never
stored or committed. The commits a round names stay reachable under `refs/atm/rounds/…` (ATM-1071 decides whether
they ride on the data ref instead). So nothing of a review is left in the working tree, and sidedb needs no
attachments for diffs.

### 5.2 The parts (ADR-013)

- **The store:** a new `StoreKind`, `items`, in the config (`store = items`, `store.ref`, `store.remote`). The `Store`
  trait's methods map onto queries and writes. Round 1's §7 inventory of where atm assumes `tasks.json` still holds,
  and is the first work (§9).
- **The review store:** a new kind, `reviews = items`. Its comments, decisions and rounds' recipes merge like tasks,
  and there is no review folder.
- **Chosen per project, and per store:** `store` and `reviews` are set separately in the project's config (ADR-013),
  so a project can keep its tasks on sidedb and its reviews as folders of files in the repository, or the other way
  round. Today's implementations (`json-git`, and the review folders) stay supported; they aren't retired by this
  design.
- **Claims:** `atm_db`'s claims store moves behind ADR-013's `CoordinationService`, implemented on `claim` items:
  - **synced:** a claim pushed is seen by other machines, and taking a task another machine's agent holds is refused
    after a pull;
  - **a lease is an expiry field:** an expired claim is ignored, never deleted in a hurry;
  - **concurrent claims:** two replicas claiming one task while apart is a concurrent write on `of`. The derived-data
    hook keeps the earlier claim by its timestamp and tells the other agent at its next command.
  - **offline:** claiming never waits for the network (§10 question 4, settled). A machine offline claims and works on
    the state it last synced; its claims go out when it is back online, and any concurrent claim is resolved then, as
    above.
- **What stays outside:** the project's folder (`config`, README, logo), workspaces (the user's state
  folder), and version control.

### 5.3 What the rules see

atm-lib's rules work on `ProjectRecord` and `ChangeData` today, assembled by the store. The adapter assembles them
from the index and the documents the rule touches, so atm-lib's rules don't change in the first steps. Making rules
ask for only what they need (one task, not the whole record) is later work that the index makes possible.

## 6. Carried over from round 1

### 6.1 The ref

| | A custom ref (`refs/atm/data`), recommended | A branch (`refs/heads/atm-data`) |
|---|---|---|
| CI | not run: workflows trigger on branches and tags | runs on every push here (ADR-015) |
| Pull requests and branch rules | none apply | rules with wildcards apply |
| Fetched by a plain `git fetch` | no: atm fetches it | yes |
| Hosts that refuse it | some (as ADR-012 met for `refs/atm/people/*`) | none |
| Protected from a force-push on GitHub | no: rulesets target branches and tags | yes |

### 6.2 Branches and worktrees

Every worktree of a clone shares the ref and the local store, so all of them see one state, and a task's status no
longer follows its branch (round 1's §3.3, §10's question 5).

### 6.3 Migration

`atm db convert --to items` reads the JSON store, the review folders and the claims, and writes them as items, under
the locks. The archive's tasks become items like any other. It sets `store = items` and `reviews = items`, removes the
task files from the tree, commits, and pushes the ref. `--to json-git` writes everything back. The ref stays on the
remote, so going back loses nothing. A stale clone meeting a converted project fetches the ref and merges what it
hadn't pushed, once.

### 6.4 Security

For `docs/security-architecture.md`:
- **A new place data comes from:** the remote's ref, written by anyone with push rights, without a pull request anyone
  reviews. Item text stays data, not commands, as task text is today.
- **A rewritten or deleted remote ref** is merged and pushed back (Loro's merge never loses a change it has seen).
- **Malformed input:** a corrupt or hostile document must fail to import with an error, never crash atm or grow
  without bound. The crate caps a document's size and a pull's total. The import of a fetched blob is fuzzed (§9).
- **No item text in commit messages** or in the index's file names.
- **The new dependencies:** `loro` and `rusqlite` (bundled SQLite), through `cargo deny`.
- **CI:** the ref triggers nothing.

## 7. The crate in public

- **Its own repository** under solo-swe, Apache-2.0 like atm, on crates.io. atm depends on it by version. While it's
  young it can live in atm's workspace and move out once its API settles.
- **No atm in it:** the kinds, rules and transports beyond git ref and folder are the application's. Its tests use
  their own kinds.
- **Its API, in one breath:** `Store::open(path, schema)`, `get`, `put` (a change: fields, links, a message),
  `query`, `links_of`, `search`, `history`, `sync(transport)`, `export`. Plus the `Transport` trait and the hooks.
- **Documented** for others: the model, the merge, the trimming rule and the encoding caveat (§4.3).

## 8. Where atm is wired to today's stores

Round 1's §7 still holds for the task store: the `Store` trait where it says files (`sizes`, `stamp`, `subscribe`,
`working_copies`, `read_coordination`, `raw`), eleven atm-lib files reaching into `atm_db::jsongit` (the project folder,
model rules kept there, the merge driver), and atm-lib naming the files (`atm vcs commit`, review keys, the base
branch's tasks, the watchers, membership). The review store and the claims store add their own:
- **The review store:** `ReviewStore` reads and writes a review's folder of files. Its comments, decisions and rounds
  move into items, each round as its recipe (ATM-1071).
- **Claims:** `atm_db::claims` is reached through the JSON store (`read_coordination`). It becomes ADR-013's
  `CoordinationService`, which nothing implements yet.
- **Archiving:** `atm db archive`, `unarchive`, the archive hint (`suggest.archive`), `Store::sizes`, the dashboard's
  archived view and its footer notice. On sidedb, these become a list filter on done tasks and `atm db
  compact`.

## 9. Implementation, in order

Step 1, the spike (ATM-1065), is done: [its report](item-store-spike.md) says go. This section is the plan it leads to,
task by task, for review before any of them is created. Each task is green on its own. The tasks go in through
`/atm-create-tasks` once this plan is approved: atm's here, the crate's in its own repository's task list once ATM-1066
has made it.

### 9.1 What the spike changed in the plan

| Finding (the report's section) | Where it lands |
|---|---|
| Concurrent writes are found from Loro's history as JSON, one call per side, only for items changed on both sides (*What held*) | S5 implements exactly that, the spike's check its first test |
| The kept value of a concurrent write is arbitrary: the higher Lamport time, then the higher peer ID (*What it settles* 1) | S6's hook gets every concurrent write; A4's rules decide, never the kept value |
| An edit from before a trim is refused whole, the document unchanged (*What it settles* 2) | S7 trims only behind every replica's recorded version, and reports a refused import as a replica too far behind |
| `decode_import_blob_meta` refuses a bad blob before any import (*What it settles* 3) | S5 runs it on everything a pull brings, then imports; S9 fuzzes both |
| The SQLite file is twice the snapshots: the description is in the snapshot and in FTS5 (*Measured*) | S4 decides between FTS5's own copy and an external-content table, measured |
| 10,000 items: writes in 226 ms, queries under a millisecond, a 40-item sync in 7 ms (*Measured*) | No change to §4.1's option C. A12's benchmark checks it end to end, with git |
| The git transport, Windows and fuzzing weren't covered (*What it didn't cover*) | S10 measures the transport's costs; S1's CI runs on Windows; S9 fuzzes |
| The five checks (*The spike's code*) | The crate's first tests (S2, S5, S7, S9), against its API |

### 9.2 sidedb's repository (S1 to S11)

Created in that repository's task list (`solo-swe/sidedb`) by A0 (ATM-1066), which makes the repository. Until then
they are planned here.

| | Task | What it is | Done when | After |
|---|---|---|---|---|
| S1 | **The skeleton** | on A0's repository: the workspace, README with the model (§2), CI on Linux, macOS and Windows, `cargo deny`, `loro` pinned at an exact version (§4.3) | an empty crate is green on all three | A0 |
| S2 | **Items and their documents** | the item (§2.1: a UUID v7, a kind set once, fields, links), the value types (scalar, text, list, counter), kinds and schemas with unknown fields carried through (§2.3), a fresh random peer per process (§3.4); `get` and `put` | the spike's *text merged* and *a deletion merged* pass on the crate's API | S1 |
| S3 | **The local store** | §4.1's option C: one SQLite file with the documents' snapshots and pending updates; a write is one transaction, documents and index together; `Store::open(path, schema)` | a crash between a document and its index rows can't happen (a test kills a write midway) | S2 |
| S4 | **The index** | fields, links both ways and FTS5 search (§2.4), rebuilt from the documents when missing or older; `query`, `links_of`, `search`; the FTS5 copy decided by measuring (§9.1) | 10,000 items queried under a millisecond, as in the spike | S3 |
| S5 | **Sync and the folder transport** | the `Transport` trait; pull, merge and push by version vectors (§3.1); every blob checked before its import; concurrent writes found from both sides' history (§3.3); caps on a document's size and a pull's total (§6.4); the folder transport | the spike's *concurrent writes found* and *a corrupt blob refused* pass between two stores sharing a folder | S4 |
| S6 | **Derived data** | the hook after every write and merge, with the merge's concurrent writes (§2.5); the `events` table; a query over time windows and buckets | a test kind's derived field and events come out the same on two replicas and after an index rebuild | S5 |
| S7 | **History trimmed** | §4.2: each replica's last version recorded, a shallow snapshot only behind all of them, over 1 MB or on demand, a replica unseen for 90 days dropped and said so | the spike's *shallow snapshot, then sync* passes, and a too-old edit is reported, not lost silently | S5 |
| S8 | **The encoding policy** | §4.3: fixtures written by each pinned Loro version, read by every upgrade in CI; the writing version recorded; a newer one refuses to write and still reads | CI reads the fixtures; a store marked by a newer Loro is read-only | S2 |
| S9 | **Fuzzing the import** | `cargo fuzz` targets for a document's import and a pull's blobs (§6.4) | an hour's run on each target without a crash or an unbounded allocation | S5 |
| S10 | **The git-ref transport** | §3.2: the fan-out tree and `store.json`, pull by tree diff, push by compare-and-set under the clone's lock, retries, offline, a rewritten or deleted remote ref (§6.4); integration tests on real git; the costs the spike didn't measure (a commit for a sync of 1, 20 and 1,000 items, the tree diff) | two clones of one bare repository converge, offline edits included, on all three platforms | S5 |
| S11 | **Export and the first release** | `export --json` (§4.4), `history`, the docs others need (§7: the model, the merge, trimming, the encoding caveat); version 0.1 on crates.io | published, with the user's approval | S6 to S10 |

### 9.3 atm's tasks (A1 to A12)

Created here. A0 comes first (Hakan, CR-422); A1 and A2 can start beside it; the others need the crate's 0.1.

| | Task | What it is | Done when | After |
|---|---|---|---|---|
| A0 | **sidedb's repository, bootstrapped** (ATM-1066) | create `solo-swe/sidedb` (public, Apache-2.0) and bootstrap it with this design: the design as its first document, its README pointing to it, and S1 to S11 as its own task list; publish a placeholder `sidedb` 0.0.0 on crates.io to hold the name (an empty library, its README saying what it will be) | the repository exists with the design and its tasks, and `sidedb` 0.0.0 is on crates.io; creating the repository and publishing are the user's to approve | ATM-1065 |
| A1 | **The ADR** | ADR-017, recording §11 with the spike's findings | approved by the user | ATM-1065 |
| A2 | **The JSON store's leaks closed** (§8), no behavior change, in four tasks | **A2a** the `Store` trait without its file methods (`sizes`, `stamp`, `subscribe`, `working_copies`, `read_coordination`, `raw`); **A2b** atm-lib off `atm_db::jsongit` (the eleven files: the project folder, the model rules kept there, the merge driver); **A2c** claims behind ADR-013's `CoordinationService`, implemented on today's claims first; **A2d** `ReviewStore` without its folder in its API | each: every suite green, nothing a user sees changed | A1 |
| A3 | **The task store on items** | `store = items` (`store.ref`, `store.remote`); the kinds of §5.1 registered; the `Store` trait mapped onto queries and writes; `ProjectRecord` assembled from the index and the documents a rule touches (§5.3) | the CLI suite passes on a project with `store = items` | A2a, A2b, S11 |
| A4 | **`atm sync` and the merge's rules** | one command for both stores; the hook's concurrent writes turned into ADR-012 §6's classes (resolved by a rule, or a `conflicts` entry for a person); ADR-009's renumbering of clashing keys | two clones' concurrent changes merge as ADR-012 §6 says, in the remote harness | A3 |
| A5 | **The archive's commands mapped** (§8) | `atm db archive` and `unarchive` on items, `suggest.archive` gone, `atm db compact` | no archive file for a project on items; compact trims as S7 does | A3 |
| A6 | **The review store on items** | `reviews = items`: comments, decisions and rounds' recipes as items, no review folder (§5.1); the folders kept as the other choice (§5.2) | the review suites pass on items and on folders; two machines' comments on one review both kept | A2d, A3, ATM-1071 |
| A7 | **Claims on items** | `claim` items behind `CoordinationService`, synced (§10 question 4), a lease as an expiry field, a concurrent claim kept by its time (§5.2) | an agent on a second machine is refused a task claimed on the first, after a sync; claims made on two machines while offline are resolved at the next sync | A2c, A4 |
| A8 | **`atm db convert`, both ways** | §6.3: JSON store, review folders and claims to items and back, under the locks; a stale clone meeting a converted project | this repository converted there and back with nothing lost (a test on a copy of it) | A5, A6, A7 |
| A9 | **The dashboard** | the worktree view without per-copy tasks, the sync line, conflicts shown, no archive view (§8) | e2e specs for each, and the app's view checked by hand, with screenshots | A4 |
| A10 | **The skills and the agents' docs** | `docs/agent/` and the skills for `atm sync` and sidedb; the agent sandbox run | the sandbox passes | A8 |
| A11 | **Security and the dependencies** | `docs/security-architecture.md` (§6.4: the ref as a new place data comes from, malformed input, no item text in commits); `loro` and `rusqlite` through `cargo deny`; atm's own encoding fixtures | the security checks pass, with the new invariants and their checks | A3 |
| A12 | **The benchmark, and the default** | 1,000, 10,000 and 50,000 tasks against the JSON store's, through git (`tests/scripts/bench.mjs`); §10 question 8 answered with the user | the numbers in `docs/`, and the user's decision on the default | A8 |

### 9.4 The order

```mermaid
flowchart LR
  SP["ATM-1065<br/>the spike, done"] --> R["A0, ATM-1066<br/>solo-swe/sidedb, sidedb 0.0.0"]
  SP --> A1[A1 ADR]
  R --> S1[S1 skeleton] --> S2[S2 items] --> S3[S3 local store] --> S4[S4 index] --> S5[S5 sync, folder]
  S2 --> S8[S8 encoding]
  S5 --> S6[S6 derived data]
  S5 --> S7[S7 trimming]
  S5 --> S9[S9 fuzzing]
  S5 --> S10[S10 git ref]
  S6 & S7 & S8 & S9 & S10 --> S11[S11 0.1 on crates.io]
  A1 --> A2[A2a to A2d<br/>leaks closed]
  A2 & S11 --> A3[A3 task store]
  A3 --> A4[A4 sync, rules] --> A7[A7 claims]
  A3 --> A5[A5 archive] & A6[A6 reviews] & A11[A11 security]
  RR["ATM-1071<br/>rounds as recipes"] --> A6
  A4 --> A9[A9 dashboard]
  A5 & A6 & A7 --> A8[A8 convert] --> A10[A10 skills] & A12[A12 benchmark, default]
```

**ATM-1067** (atm on sidedb from crates.io) planned what §9.3 now plans, with §10's atm questions. This plan
replaces its task list. §10's questions are settled in A1's ADR, so ATM-1067 is skipped once this plan is approved.

### 9.5 With the user

- **Creating `solo-swe/sidedb` and publishing its placeholder** (A0, ATM-1066), and **publishing 0.1** (S11): the
  user's to approve. Its name is settled (§10 question 1).
- **§10's open questions**, in A1's ADR (1 to 4 and 7 are settled). This plan follows each one's recommendation; a
  different answer changes the task it names.
- **The default for new projects** (question 8), with A12's numbers.

## 10. Open questions for review

1. **The crate's name.** Settled: **sidedb** (Hakan, CR-422). Free on crates.io and as `solo-swe/sidedb` on
   2026-12-15. Two small personal GitHub repositories use the name (`Viesha/sidedb`, last changed 2022, and
   `Parkchansik/sideDb`, 2023).
2. **One document per item:** settled (Hakan, CR-422). Small sync units, lazy loading, per-item history and trimming;
   lists come from the index, so one per kind's single import isn't needed (the spike: 10,000 items load in 67 ms,
   and a list opens none).
3. **The index:** settled (Hakan, CR-422): SQLite with FTS5, as the spike used (queries under a millisecond at 10,000
   items, 2 ms full-text at 50,000).
4. **Claims:** settled (Hakan, CR-422): synced, and never needing the network. Offline, a machine keeps claiming and
   working on what it last saw; its claims go out at the next sync, and two claims on one task made apart are resolved
   then (§5.2).
5. **Status and branches:** "done everywhere at once", with merged PRs saying when work reached the base branch? Or
   *done on `<branch>`* until it merges?
6. **The signal ref** (ADR-012 §5.2): retired for projects on sidedb, since the data ref pushed on every start
   does its job?
7. **Rounds' diffs:** settled (Hakan, CR-422): not stored at all. A round stores how to compute its diff, and the diff
   is cached locally (§5.1, ATM-1071).
8. **The default:** new projects get `items` when §9's last step's benchmark is no slower than the JSON store, the
   merge has met real concurrent changes on two machines (the remote harness), and it has run on this repository for a
   sprint, converted there and back with nothing lost?

## 11. What the ADR records

- sidedb as its own crate, its model (§2) and its sync (§3), with Loro as the merge.
- Its place in ADR-013: the store, the review store and coordination as parts implemented on it.
- ADR-012 §6's merge classes kept, by derived-data rules over the concurrent writes Loro's history shows.
- No archive: history trimmed behind every replica's version instead.
- The encoding policy (§4.3).
