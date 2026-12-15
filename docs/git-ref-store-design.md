# Design: atm on sidedb, for its tasks and reviews (ATM-1061)

- **Status:** draft for review with Hakan, 2026-12-15, round 3.
  - **Split in CR-422:** sidedb itself (its model, sync, storage and plan) is [its own design](sidedb-design.md),
    which seeds its repository. This document is how atm uses it, and stays here.
  - **This round:** §5 is the task plan the spike leads to (ATM-1065, [its report](item-store-spike.md)).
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
    A --> K[atm's kinds, rules and derived-data hooks]
  end
  A --> S["sidedb (a crate atm depends on by version)"]
  S -- "git push / fetch refs/atm/data" --> O[(remote)]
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
- **Every item's history,** by whom and when.

What it costs:
- **A new dependency at the core of atm's data:** sidedb, and through it `loro` (MIT), whose binary encoding has no
  stated compatibility promise across 1.x ([sidedb §4.3](sidedb-design.md#43-encoding)).
- **The data isn't readable with plain git tools any more** (round 1's JSON files were): atm reads it, and exports it
  as JSON.
- **A larger build than round 1:** an adapter, three stores moved, conversion.

## 2. atm on sidedb

### 2.1 The kinds

| Kind | Fields (text in italics) | Links |
|---|---|---|
| `project` | key, name, vocabularies, workflow, components, review modes, repository | none |
| `sprint` | name, goal, release, due, state, order | none |
| `release` | name, state, PRs | none |
| `task` | key, name, *description*, status, type, priority, labels, files, sprint, review mode, `with`, owner, worker and its heartbeat (§2.2), timestamps, notes (a list) | `depends_on` → task (another project's too, ADR-007), `in` → sprint, `from` → inbox item |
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

**Keys:** a task's key (`ATM-12`) is atm's field. ADR-009 keeps it: numbers are given locally, and a clash a merge
brings is renumbered by atm's derived-data hook, on the side that isn't the remote's.

**Where the work is** (§6 question 5): a task has one status, the same from every branch and worktree, as in a task
tracker like JIRA. Beside it, atm derives where the task's work is, from version control and never stored: its
commits (already recorded on the task), the branch they are on, its PR and whether it is merged into the base branch
(`/atm-push` records PRs), and the release that contains it. The card and the details show it, like JIRA's
development panel: "Done · on `fast-releases`, not in `main` yet". It replaces round 1's *done on `<branch>`*.

**Derived data and events** are atm's hooks on sidedb's ([sidedb §2.5](sidedb-design.md#25-derived-data)): a task's
ready or blocked, waiting-for and overdue; a review's open comments; the events today's stats, timeline and agents
views are built from.

### 2.2 The parts (ADR-013)

- **The store:** a new `StoreKind`, `items`, in the config (`store = items`, `store.ref`, `store.remote`). The `Store`
  trait's methods map onto queries and writes. Round 1's §7 inventory of where atm assumes `tasks.json` still holds,
  and is the first work (§5).
- **The review store:** a new kind, `reviews = items`. Its comments, decisions and rounds' recipes merge like tasks,
  and there is no review folder.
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
  - **Two takes while apart** (offline, or within a sync's minute) are a concurrent write on `worker`: atm's hook keeps
    the earlier one and tells the other at its next command. Never waiting for the network (§6 question 4).
  - **What stays on the machine:** one code-changing agent per working copy (ADR-013 C2) and a session's current task
    (C3) are about this machine's folders, not the project. They stay local, as warnings with the other session named,
    not refusals.

  So the cross-machine `CoordinationService` of ADR-013 §4 (backends, tiers, domains) and the `claim` kind go. The
  model is ATM-974's to design with its review ownership; this design builds on it.
- **Sync, often and in the background** (Hakan, CR-422): no command waits for the network. Each write commits to the
  local ref and returns; `atm service` (the one server per user) syncs every project on sidedb in the background:
  soon after a local write, and otherwise every `store.sync_interval` (configurable per project, a minute by
  default). Offline, it retries quietly and says on the dashboard's sync line how long it has been. `atm sync` syncs
  at once, for a person who wants it now.
- **Where sidedb's file lives:** `.git/atm/items.sqlite`, in the clone's common git folder, shared by every worktree,
  never in the working tree or committed ([sidedb §4.1](sidedb-design.md#41-local)).
- **What stays outside:** the project's folder (`config`, README, logo), workspaces (the user's state folder), and
  version control.

### 2.3 What the rules see

atm-lib's rules work on `ProjectRecord` and `ChangeData` today, assembled by the store. The adapter assembles them
from sidedb's index and the documents the rule touches, so atm-lib's rules don't change in the first steps. Making
rules ask for only what they need (one task, not the whole record) is later work that the index makes possible.

**Concurrent writes** ([sidedb §3.3](sidedb-design.md#33-concurrent-writes-found)) go through ADR-012 §6's rules: a
status changed to two different statuses, or a field the rules can't resolve, becomes a `conflicts` entry on the task
for a person. Anything a rule resolves (a later `done` over `in_progress`, say) is written as the rule's value. The
value Loro kept is never taken as the answer: it is arbitrary.

## 3. Carried over from round 1

### 3.1 The ref

| | A custom ref (`refs/atm/data`), recommended | A branch (`refs/heads/atm-data`) |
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

`atm db convert --to items` reads the JSON store, the review folders and the live claims (each becoming its task's worker), and writes them as items, under
the locks. The archive's tasks become items like any other. It sets `store = items` and `reviews = items`, removes the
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
- **The new dependencies:** `sidedb`, `loro` and `rusqlite` (bundled SQLite), through `cargo deny`.
- **CI:** neither ref triggers anything.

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
  archived view and its footer notice. On sidedb, these become a list filter on done tasks and `atm db compact`.

## 5. Implementation, in order

Step 1, the spike (ATM-1065), is done: [its report](item-store-spike.md) says go. sidedb's own tasks, S1 to S11, are
in [its design](sidedb-design.md#72-the-tasks-s1-to-s11) and go into its repository's task list. This section is
atm's: the tasks created here once this plan is approved, through `/atm-create-tasks`. Each is green on its own.

### 5.1 atm's tasks (A0 to A12)

A0 comes first (Hakan, CR-422); A1 and A2 can start beside it; A3 onwards need sidedb's 0.1 (S11).

| | Task | What it is | Done when | After |
|---|---|---|---|---|
| A0 | **sidedb's repository, bootstrapped** (ATM-1066) | create `solo-swe/sidedb` (public, Apache-2.0) and bootstrap it with [sidedb's design](sidedb-design.md): the design as its first document, its README pointing to it, and S1 to S11 as its own task list; publish a placeholder `sidedb` 0.0.0 on crates.io to hold the name (an empty library, its README saying what it will be) | the repository exists with the design and its tasks, and `sidedb` 0.0.0 is on crates.io; creating the repository and publishing are the user's to approve | ATM-1065 |
| A1 | **The ADR** | ADR-017, recording §7 with the spike's findings | approved by the user | ATM-1065 |
| A2 | **The JSON store's leaks closed** (§4), no behavior change, in four tasks | **A2a** the `Store` trait without its file methods (`sizes`, `stamp`, `subscribe`, `working_copies`, `read_coordination`, `raw`); **A2b** atm-lib off `atm_db::jsongit` (the eleven files: the project folder, the model rules kept there, the merge driver); **A2c** today's claims split as ATM-974 designs them: the worker and its heartbeat read through the `Store`, the working copy and the session's current task a local record of their own; **A2d** `ReviewStore` without its folder in its API | each: every suite green, nothing a user sees changed | A1 |
| A3 | **The task store on items** | `store = items` (`store.ref`, `store.remote`); the kinds of §2.1 registered; the `Store` trait mapped onto queries and writes; `ProjectRecord` assembled from the index and the documents a rule touches (§2.3); *where the work is* derived for each task (§2.1) | the CLI suite passes on a project with `store = items`; a task's branch, PR, merge and release come out right before and after its PR merges | A2a, A2b, S11 |
| A4 | **Sync in the background, `atm sync`, and the merge's rules** | `atm service` syncing each project on sidedb in the background, soon after a write and every `store.sync_interval` (§2.2); `atm sync` at once, one command for both stores; the hook's concurrent writes turned into ADR-012 §6's classes (resolved by a rule, or a `conflicts` entry for a person, §2.3); ADR-009's renumbering of clashing keys | two clones' concurrent changes merge as ADR-012 §6 says, in the remote harness; a change made on one machine is seen on the other within the interval, with no command run there; offline, commands go on and the change goes out once back | A3 |
| A5 | **The archive's commands mapped** (§4) | `atm db archive` and `unarchive` on items, `suggest.archive` gone, `atm db compact` | no archive file for a project on items; compact trims as sidedb does | A3 |
| A6 | **The review store on items** | `reviews = items`: comments, decisions and rounds' recipes as items, no review folder (§2.1); the folders kept as the other choice (§2.2) | the review suites pass on items and on folders; two machines' comments on one review both kept | A2d, A3, ATM-1071 |
| A7 | **Owner, worker and heartbeat on items** | the task's fields, synced (§6 question 4); taking over in one step; two takes made apart kept by time (§2.2) | a loop on a second machine skips a task worked on the first, after a sync; a new session or a person takes a task over with one command; takes made on two machines while offline are resolved at the next sync | A2c, A4, ATM-974 |
| A8 | **`atm db convert`, both ways** | §3.3: JSON store, review folders and live claims (as workers) to items and back, under the locks; a stale clone meeting a converted project | this repository converted there and back with nothing lost (a test on a copy of it) | A5, A6, A7 |
| A9 | **The dashboard** | the worktree view without per-copy tasks, the sync line, conflicts shown, no archive view (§4), where each task's work is on its card and in its details (§2.1) | e2e specs for each, and the app's view checked by hand, with screenshots | A4 |
| A10 | **The skills and the agents' docs** | `docs/agent/` and the skills for `atm sync` and sidedb; the agent sandbox run | the sandbox passes | A8 |
| A11 | **Security and the dependencies** | `docs/security-architecture.md` (§3.4); `sidedb`, `loro` and `rusqlite` through `cargo deny`; atm's own encoding fixtures | the security checks pass, with the new invariants and their checks | A3 |
| A12 | **The benchmark, and the default** | 1,000, 10,000 and 50,000 tasks against the JSON store's, through git (`tests/scripts/bench.mjs`); §6 question 8 answered with the user | the numbers in `docs/`, and the user's decision on the default | A8 |

### 5.2 The order

```mermaid
flowchart LR
  SP["ATM-1065<br/>the spike, done"] --> R["A0, ATM-1066<br/>solo-swe/sidedb, sidedb 0.0.0"]
  SP --> A1[A1 ADR]
  R --> SD["sidedb's S1 to S11<br/>(its own repository)"] --> V["sidedb 0.1"]
  A1 --> A2[A2a to A2d<br/>leaks closed]
  A2 & V --> A3[A3 task store]
  A3 --> A4[A4 sync, rules] --> A7[A7 owner, worker]
  OW["ATM-974<br/>owner, worker, no lock"] --> A7
  A3 --> A5[A5 archive] & A6[A6 reviews] & A11[A11 security]
  RR["ATM-1071<br/>rounds as recipes"] --> A6
  A4 --> A9[A9 dashboard]
  A5 & A6 & A7 --> A8[A8 convert] --> A10[A10 skills] & A12[A12 benchmark, default]
```

**ATM-1067** (atm on sidedb from crates.io) planned what §5.1 now plans, with §6's atm questions. This plan replaces
its task list. §6's questions are settled in A1's ADR, so ATM-1067 is skipped once this plan is approved.

### 5.3 With the user

- **Creating `solo-swe/sidedb` and publishing its placeholder** (A0, ATM-1066), and **publishing 0.1** (sidedb's S11):
  the user's to approve.
- **§6's open questions**, in A1's ADR. This plan follows each one's recommendation; a different answer changes the
  task it names.
- **The default for new projects** (question 8), with A12's numbers.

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
   What the rules read is one fact any store gives ("someone else is working on this task"). ATM-1072 fixes ADR-012
   and ADR-013 to say so.
7. **Rounds' diffs:** settled (Hakan, CR-422): not stored at all. A round stores how to compute its diff, and the diff
   is cached locally (§2.1, ATM-1071).
8. **The default:** new projects get `items` when A12's benchmark is no slower than the JSON store, the merge has met
   real concurrent changes on two machines (the remote harness), and it has run on this repository for a sprint,
   converted there and back with nothing lost?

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
