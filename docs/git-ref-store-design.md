# Design: an item store, synced with Loro over git, for atm's tasks, reviews and claims (ATM-1061)

- **Status:** draft for review with Hakan, 2026-12-15, round 2. Round 1 put tasks on a git ref as JSON files. Hakan's
  comment in CR-414 widened it: a data store for arbitrary items, a public crate of its own others can use, with a data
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

1. **The item store, a crate of its own** (working name `itemstore`, the name is §10's first question). It knows
   nothing about tasks:
   - **Items:** each has an ID, a kind, key/value fields and links to other items.
   - **History and merging:** each item is a Loro document, so its history is kept and two replicas' changes merge.
   - **Querying:** a local index answers lists, filters, link lookups and full-text search without loading every item.
   - **Derived data:** the application's own rules compute it after every change and every merge, never stored in the
     documents.
   - **Sync:** push, pull and merge through a transport. A git ref is the first transport. A folder is the second, for
     tests and for replicas sharing a disk.
2. **atm on it:** an adapter maps the project's tasks, sprints, releases, meta, inbox, reviews and claims to kinds of
   items. It implements ADR-013's store, review store and coordination parts over the item store, behind the traits
   they already have.

```mermaid
flowchart TB
  subgraph atm["atm"]
    L[atm-lib rules] --> A[adapter: Store, ReviewStore, claims]
  end
  subgraph crate["itemstore (a crate of its own)"]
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
| Readable from the shell | `itemstore export` either way | the same | the same, or `sqlite3` | `git cat-file`, still Loro |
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

`itemstore export --json` (and `atm db export`) writes every item as JSON: its fields, links and history summary. It's
the way out, the input for debugging, and what `atm doctor` checks against the schema.

## 5. atm on the item store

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

A round's diff stays a file in the review's folder in the working tree, as now: it's large, written once and never
merged. The review item names it. Moving rounds into the store as blobs is for later.

### 5.2 The parts (ADR-013)

- **The store:** a new `StoreKind`, `items`, in the config (`store = items`, `store.ref`, `store.remote`). The `Store`
  trait's methods map onto queries and writes. Round 1's §7 inventory of where atm assumes `tasks.json` still holds,
  and is the first work (§9).
- **The review store:** a new kind, `reviews = items`. Its comments and decisions merge like tasks, and the review
  folder keeps only rounds' diffs.
- **Claims:** `atm_db`'s claims store moves behind ADR-013's `CoordinationService`, implemented on `claim` items:
  - **synced:** a claim pushed is seen by other machines, and taking a task another machine's agent holds is refused
    after a pull;
  - **a lease is an expiry field:** an expired claim is ignored, never deleted in a hurry;
  - **concurrent claims:** two replicas claiming one task while apart is a concurrent write on `of`. The derived-data
    hook keeps the earlier claim by its timestamp and tells the other agent at its next command.
  - Whether claims sync, or stay local items synced with nothing, is §10's question 4.
- **What stays outside:** the project's folder (`config`, README, logo, rounds' diffs), workspaces (the user's state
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
- **The review store:** `ReviewStore` reads and writes a review's folder of files. Its comments and decisions move into
  items, and its rounds stay files.
- **Claims:** `atm_db::claims` is reached through the JSON store (`read_coordination`). It becomes ADR-013's
  `CoordinationService`, which nothing implements yet.
- **Archiving:** `atm db archive`, `unarchive`, the archive hint (`suggest.archive`), `Store::sizes`, the dashboard's
  archived view and its footer notice. For the item store, these become a list filter on done tasks and `atm db
  compact`.

## 9. Implementation, in order

Proposed, each green on its own. They go into the backlog through `/atm-create-tasks` once this design and its ADR are
approved:

1. **Spike: Loro proves the merge.** Two replicas of a task item, changed apart. The concurrent writes found (§3.3),
   text merged, a deletion merged, a shallow snapshot behind every replica's version, an import of a corrupt blob
   refused. Measured: 10k items' load, query and sync. The result decides whether the rest goes ahead.
2. **The ADR** (§11).
3. **The crate's core:** items, kinds and schemas, the local documents, the index with search, derived-data hooks, the
   folder transport; tests on its own kinds, fuzzing the import.
4. **The git-ref transport:** the tree, compare-and-set, pull by tree diff, push with retries, offline, a rewritten
   remote; integration tests on real git.
5. **The JSON store's leaks closed** (round 1's §7, here §8), so a second store fits; no behavior change.
6. **atm's task store on it** (`store = items`), the archive's commands mapped (§8), `atm sync` for both stores, the
   skills moved to it (the agent sandbox run before the release PR).
7. **The review store on it,** rounds staying files.
8. **Claims on it,** behind `CoordinationService`.
9. **`atm db convert`,** both ways, and a stale clone meeting a converted project.
10. **The dashboard:** the worktree view without per-copy tasks, the sync line, conflicts shown, no archive view.
11. **Security and docs,** and the benchmark: 1k, 10k and 50k tasks against the JSON store's.

## 10. Open questions for review

1. **The crate's name.** `itemstore` is a placeholder. A name of its own matters for crates.io.
2. **One document per item** (recommended: small sync units, lazy loading, per-item history and trimming) or one per
   kind? One per kind would make a list one import, at the cost of loading everything for everything.
3. **The index:** SQLite with FTS5 (recommended), tantivy plus tables, or an index of our own?
4. **Claims:** synced, so machines see each other's claims (recommended), or kept local as today?
5. **Status and branches:** "done everywhere at once", with merged PRs saying when work reached the base branch? Or
   *done on `<branch>`* until it merges?
6. **The signal ref** (ADR-012 §5.2): retired for projects on the item store, since the data ref pushed on every start
   does its job?
7. **Rounds' diffs:** stay files in the working tree (recommended for now), or blobs on the ref?
8. **The default:** new projects get `items` when §9's last step's benchmark is no slower than the JSON store, the
   merge has met real concurrent changes on two machines (the remote harness), and it has run on this repository for a
   sprint, converted there and back with nothing lost?

## 11. What the ADR records

- The item store as its own crate, its model (§2) and its sync (§3), with Loro as the merge.
- Its place in ADR-013: the store, the review store and coordination as parts implemented on it.
- ADR-012 §6's merge classes kept, by derived-data rules over the concurrent writes Loro's history shows.
- No archive: history trimmed behind every replica's version instead.
- The encoding policy (§4.3).
