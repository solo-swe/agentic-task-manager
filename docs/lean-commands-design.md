# Lean commands: every atm command does only the work it needs

Status: proposed (2026-12-24), for Hakan's review. Follows the profile taken while benchmarking sidedb (ATM-1090).

## 1. What was measured

A release atm, 10,000 tasks (`tests/scripts/bench.mjs`'s generator), `ATM_TIMINGS` phases added to the sidedb store
and to `atm db convert`.

**A status change on sidedb: 1.5 s, of which the write is 3 ms.**

| Step | Time |
|---|---|
| Full read #1: claim renewal, before every command, opens the project a second time and lists every task | ~570 ms |
| Full read #2: the command reads the whole record | ~560 ms |
| ↳ each full read: sidedb's change feed from the start ~430 ms, atm's decode ~100 ms, the records built ~27 ms | |
| atm's rules on the whole record (a snapshot of every task, the ready tasks recomputed) | ~45 ms |
| The plan: every item's fields compared, before and after | ~20 ms |
| **The import of the one item that changed** | **~3 ms** |
| The feed read back after the write | ~37 ms |
| The rest (open, the view printed) | ~190 ms |

On the files the same command takes 650 ms, `tasks.json` parsed three times (~90 ms each) for the same reason: a
second project opened for claim renewal, and whole reads where one task is asked for.

**A full read, split** (2026-12-25, after task e): of the 526 ms a full read of 10,000 items takes on sidedb, atm's
decoding is 64 ms (about 6 µs an item, the status read in place); the other 460 ms is sidedb's feed. `atm task list
--json` takes 2.1 s, so 1.55 s of it is outside the store: the views and their printing (task n).

**`task list` after task n** (2026-12-25): 0.9 s of the 2.1 s. A plain list's rows are the task, its kind and its
priority, so it builds no views and looks up no commit places (530 ms of git, never printed); the planned sprints are
worked out once, not twice. What is left is the full read (550 ms, sidedb's feed: SDB-IN-17) and, on a project still
in phases, as the benchmark's fixture is, the phases planned as sprints (270 ms; none on a project with sprints).
`--derived` still builds the views. The 300 ms target waits on the feed's throughput or on the service (§3.7).

**`task state` after task h1** (2026-12-25): about 52 ms of the 1.5 s, with no full read. The command reads its
scope by name (0.6 ms), its rules take under 0.1 ms, and the write of its change set reads the items it names and
imports them (2.6 ms), with no read back. What follows the write reads no task in full: the reminder to watch the
reviews reads only the tasks the open reviews name, and the start's view is styled from the settings. Of what is
left, ~9 ms is opening the database; on a project with no reviews database yet (the benchmark's), ~16 ms is that
database looked for at each review read and the clone's first sync tried at every command, as no database is kept
here. `loop next --claim` reads every task once, to choose among them, and writes only its change set.

**The data-problems check after task t** (2026-12-25): it was never a full read on sidedb (its store reports no
task's problems, only a `tasks.json` left over); the reads left in `task details` and `task deps` were the history's
task lookup and the dependents' scan, now read by name. A command that names tasks is refused for the settings'
problems and for those tasks' own, not for another task's: `task details T-2` works while T-1 is malformed. A command
over every task (`project status`, the lists) is still refused, and so is every write on the files store, which
rewrites `tasks.json` whole and would lose what it can't read. `task note` and `task edit` still read every item on
sidedb, through the whole-record write: task h2.

**Edits, notes, the conversation and new tasks after task h2** (2026-12-25): on sidedb `task note`, `edit`, `comment`,
`resolve`, `add`, `undo` and `redo` read no task in full. A note or a comment reads its task alone and writes it
alone; an edit reads the task, the tasks it links to and their dependencies, as deep as they go, so a cycle is still
found; a new task reads the tasks it names and the highest-numbered task, for its number. The change set carries new
tasks and the settings they move (the next number), checked like an update: two adds at once can't take one number.
As a command reads its scope before the store's lock, one that finds its tasks changed by another meanwhile reads
them again and runs its rule again (up to 50 times), so commands at once still all land, as they did when every one
read the whole record under the lock. A project without task keys, whose IDs are counted over every task, still reads
them all to add one. Every command in the guard reads no task in full on sidedb.

**The project's lists and settings after task h3** (2026-12-25): on a store that reads a task alone and keeps no
archive (sidedb), a change to the settings alone reads and writes the settings alone: `sprint edit` and `start`,
`release add`, `edit` and `archive`, `component add` and `edit`, `project workflow set`, the logo, and filling the
repository and the project's ID. A rename reads the settings and the tasks holding the value, by a query, and writes
those: `label rename`, `release rename` (its tasks and the sprints delivering to it), `component rename`,
`project vocab rename`. The sidedb schema's fourth version indexes a task's release for that query. Still read whole,
each for a reason: a sprint's rename, close, move and delete, and `sprint add` (a task's sprint history names sprints,
in any case, which no query reaches), `release add --pr` and `release edit --released` (tasks found by their pull
requests, or by the release their sprint delivers to), `component add|edit --assign` (globs against every task's
files), `vcs repository` (pull request links on every task), and `db init --meta-file` (a changed vocabulary moves
what the store derives on every task: a status's kind, a priority's rank). The files store reads them all, as it must.

**The inbox after task h4** (2026-12-25): on sidedb `inbox add`, `edit`, `reply`, `discard`, `restore`, `inject` and
`show` read no task in full. An item is read by its number, the tasks made from it by a query on their `from` (indexed
in the schema's fourth version), the tasks `inject` names alone; a new item is numbered after the highest item, as a
collection other than the tasks has no settings of its own (ADR-020). `task details` of a done task no longer reads
every task for the workflow's base branch either.

**One batch a write after task j** (2026-12-25): on sidedb a write, a change set or a whole-record change, runs in
one batch: its reads, its imports and its links with no sync between them, and a sync once after, if one is due. A
review's write is one import already. Holding syncs over a whole command, from its first read to its last write, is
the service's to decide when the CLI goes through it (task l): a command opens its store once, and the store's own
schedule says when it syncs.

**Convert after task k** (2026-12-25): a new store's tasks are written as a change set of new tasks, with no read back
and counted from what was carried; the reviews in one batch, every review settled once before the import and once
after the bare reviews went in, for the replies, rather than four times per review. This repository (1,309 tasks, 78
inbox items, 539 reviews) converts in 2.3 s, the reviews in 0.46 s (13.1 s before). 10,000 tasks take 10.4 s, 9.7 s
of it sidedb's two imports, items then links. That share is the schema's: on a bare schema sidedb imports 10,000 items
in 0.36 s and links them in 0.55 s, in memory; with atm's indexes, searched fields and derived values, 1.7 s and 3.1 s.
Each link is an update that runs them again on its item, while a link written in the line that creates the item costs
little, which sidedb 0.7 can't do for an item made in the same import (SDB-IN-17). The 2 s goal for 10,000 tasks waits
on that.

**The reminder's cost after task u** (2026-12-25): every command an agent runs checks whether it watches its reviews.
That check gave every review its tasks' keys now, each key resolved by reading the project's settings twice: on this
repository converted to sidedb (539 reviews) every command took 3.7 s, profiled with perf. It now keys only the
reviews still in play, the only ones it looks at, and finds an agent listening elsewhere among the active tasks
alone. A command there takes about 0.5 s. What is left of it: the reviews' feed read whole once a process (~110 ms),
and a review's old key checked against every task's aliases (one full read, ~100 ms) (task v).

**After task v** (2026-12-25): a command there takes ~130 ms, `task details` and `review comments` alike. On sidedb a
review asked for by its number is read by query, with the reviews that share its number (to tell `CR-7.1` from
`CR-7.2`) and their parts; a listing by status, or of the reviews changed since a time (by the review item's last
write), reads only those. The review-watch reminder asks for the reviews in play, the unread line for those changed
since the agent last read, the orphan check for the answerable. A review's old key finds the tasks that held it by
the aliases index, the schema's fifth version. The settings are kept while the database's cursor stands, so a
command reads them once. What is left: starting the process and opening both databases, the active tasks read twice
(claim renewal and the listening check), and, once for an agent's first command in a project, the reviews read whole
to start its inbox.

**Full reads per command** (the CLI suite's guard, `tests/scripts/lean-commands.test.mjs`, each store timing a read
of all its items as `store: every item read`): every command about one task (`task details`, `deps`, `state`, `note`,
`edit`) reads every item 6 to 7 times on the files and 3 times on sidedb. After h1, `task state` on sidedb reads
none.

**A command on a 3-task project:** 3 ms on the files, ~25 ms on sidedb: opening the repository and the database,
upgrading the schema and attaching the schedule on every open, the reviews' database too.

**`atm db convert` of 10,000 tasks: 12.1 s.** `tasks.json` read 0.17 s; the database created 0.04 s; the plan
0.06 s; **the import of 10,000 items, one call, 3.8 s (~380 µs an item); a second import for the links, as they need
the new items' IDs, 5.9 s (~590 µs a link)**; the feed read back 1.6 s; the sync 0.11 s. Neither a batch nor a
manual-sync handle is used. **This repository (538 reviews): 15.4 s, 13.1 s of it the reviews:** each review imported
reads and settles every review already in the store, so the cost grows with the square of their number.

**jsongit plays no part on sidedb:** a command on a project on sidedb parses no `tasks.json` and keeps no file up to
date; it takes the task folder's lock file and checks that no `tasks.json` is left over, both trivial. Nothing here
calls for converting every project to sidedb; the files store gains from the same changes.

## 2. Why

1. **Every command builds the whole project.** atm-lib's rules work on a `ProjectRecord` of every task, and
   `Store::change` hands the whole record to a closure and diffs it afterwards. That was cheap when the store was one
   JSON file read once; on sidedb it means reading, decoding and comparing every item to write one.
2. **A command opens its project more than once.** Claim renewal opens its own project before the command opens its
   own, so the stores are opened and read twice.
3. **The feed is used as a loader.** The sidedb store fills its snapshot by reading the change feed from the start:
   every item, every field, decoded whether asked for or not.
4. **Decoding copies.** Each item's fields are cloned into a map of owned strings, copied again to add the status ID,
   then deserialized through serde.
5. **The open is repeated work.** Each command opens the repository, upgrades the schema, attaches the schedule and
   opens the reviews' database, whatever it needs.
6. **Each command is a new process.** Whatever a command opened and read is gone when it exits; the next starts cold.
   `atm service`, one per user, already keeps an open store per project, up to date from the change feed, for the
   dashboard; the CLI doesn't use it.

## 3. The design

### 3.1 One open per process

A command opens its project once. Claim renewal, the command and anything after them share that project and its
stores. A store opens nothing until it is asked for: the reviews' database only for a command about reviews.

### 3.2 Reads by key and by index, never every item

- **One task:** resolved by its key, ID or alias through the store's index (`read_tasks`, and a key lookup), decoded
  alone. `details`, `show`, `note`, `edit`, `comment`, `state` read nothing else of the tasks.
- **A few tasks:** a task's dependencies and the tasks that depend on it (`tasks_naming`), the agent's own tasks by
  their worker, the ready tasks (sidedb's derived `ready`, already indexed).
- **The settings:** the project's settings item and its statuses, without a task.
- **Lists:** `task list` and the dashboard read the fields they show, a page at a time where there are pages; the
  routes already do since ATM-1257.
- **Every item is read only by what needs every item:** `atm doctor`, `atm db convert`, an export, and the first load
  of the service's cache.

### 3.3 Writes of what changed: the change set

atm-lib's rules stop taking and returning the whole record. Each rule reads a **scope** (the tasks it names, those it
needs to judge them, the settings) and gives a **change set**: the items it creates, the fields it sets and unsets on
each, the links it makes and removes. The store writes exactly that:

- **sidedb:** the change set is the import's lines, in one batch; when the store syncs is its own, never inside the
  write. No plan
  over every item, no read back: the batch gives the items it wrote, and the open snapshot (in the service) takes them
  from the feed.
- **json-git:** reads its file under the lock as today, applies the change set, writes the file. Its cost stays one
  parse and one write, now once a command.

The rules stay in atm-lib and stay one implementation for both stores. What follows a change (the tasks it made
ready, the view printed) is read from the change set and a scoped read, never recomputed from every task. Keys two
clones gave alike are renumbered when a sync brings the other clone's tasks, not on every change.

[ADR-021](adr/ADR-021-rules-emit-change-sets.md) decides how: each rule reads what it names and returns its change set
as explicit operations (create, set and unset with the values they replace, links, remove, move), which the store
applies; nothing compares records.

As built (tasks i1 to i5a): a rule still changes a `ChangeData`, but one holding only its scope (the tasks it names
and those the clone claims, the holders of a value, or every task for the few whole-project commands: sprint add,
close, delete and rename, release marks, archive, delete, `vcs pushed`, `vcs repository`), and the scope turns what it
changed into the change set: updates, archived tasks' updates, removals (a task deleted, or moved between the working
tasks and the archive) and both settings. The comparison is over the scope's few tasks, never the store's. sidedb
renumbers keys after `sync` and after a write whose batch synced, as a change set of the tasks that move.

### 3.4 Claim renewal reads only the agent's own tasks

Claim renewal is not a claim per task: it scans every task to find the one or two this agent works on, then writes
only those. It becomes: the local record of this machine's claims, and the tasks whose worker is this agent (by
index), read when a renewal can be due; a heartbeat written to each of them, at most every ten minutes, in the
command's own batch. Nothing is read when nothing can be due.

### 3.5 Decode what is asked, without copies

An item is decoded only when atm asks for it, straight from sidedb's item into atm's type (a deserializer over the
item's fields, the status ID read in place), with no map of owned strings in between.

### 3.6 The open costs what it must

The schema is upgraded only when the database's schema isn't atm's latest (a version compared, not a schema written);
the schedule and the author are set once; the reviews' database is opened only when asked for. A command on a small
project costs about what it costs on the files.

### 3.7 `atm service` keeps the stores open

The service already holds each project's store open and current. With it running, a CLI command's store calls go to
it over its local socket (the one the app's remote projects use, ADR-013's same-user rule, I39): reads from its open
snapshot, writes as one batch through its handle. The command keeps its own context (its actor, its working copy, its
clock); the service holds the data. Without a service the command opens the store itself, as §3.1 to §3.6 make cheap.
A design task settles the calls, their security (who may ask, for which project) and what the service does when a
command's store is behind: [docs/cli-through-service-design.md](cli-through-service-design.md) (task l).

**Not taken** (2026-12-25, CR-541): the cold open is milliseconds once §3.1 to §3.6 are in, and the reads of every
task wait on sidedb's read speed (task q), not on a service. Tasks m1 and m2 are skipped.

### 3.8 Convert in one pass

`atm db convert` writes the tasks as one batch on a manual-sync handle, their links in the same batch, and counts what
it wrote from the change set, with no read back. Reviews are imported without reading and settling every review each
time: one batch for all of them.

### 3.9 Guards

- The benchmark measures each command at 1,000, 10,000 and 50,000 tasks on both stores, in CI at 10,000, with
  budgets.
- A CLI test runs every single-task command with `ATM_TIMINGS` on 10,000 tasks and fails when one reads every item,
  as `bench.mjs --page --check` does for the dashboard's routes.

## 4. Targets

| On 10,000 tasks, a release atm | Today | Target, no service | Target, with the service |
|---|---|---|---|
| A command on a 3-task project, sidedb | 25 ms | ≤ 5 ms | ≤ 5 ms |
| `task state` (start, done) | 1.5 s | ≤ 30 ms | ≤ 10 ms |
| `task details` | 1.2 s | ≤ 20 ms | ≤ 5 ms |
| `task list` | 2.7 s | ≤ 300 ms | ≤ 100 ms |
| The same on the files | 0.65 s | one parse (~100 ms) | — |
| `db convert`, 10,000 tasks | 12 s | ≤ 2 s | — |
| `db convert`, this repository's 538 reviews | 13 s | ≤ 2 s | — |

What is left after these is sidedb's own import and feed speed, asked of sidedb (task q).

## 5. Tasks

In order: measure, then the cheap fixes any store gains from, then the change set, then the service. Each says what
it removes.

| | Task | Removes | Depends on |
|---|---|---|---|
| a | **Measure:** the phases committed, `bench.mjs --stores` fixed (its sizes, the clone's bytes), the open's cost split, the CLI guard of §3.9 added (failing cases marked to do) | guessing | — |
| b | **One open per process:** claim renewal and the command share the project and its stores, on both stores | full read #1, the second `tasks.json` parse | a |
| c | **Claim renewal reads only the agent's own tasks** (§3.4), its heartbeats in the command's write | the scan of every task | b |
| d | **Single-task commands read by key** (§3.2): resolving a key or ID through the index, `details`, `show`, `note`, `edit`, `comment` reading their task alone | full read #2 for them | b |
| e | **Decode what is asked, without copies** (§3.5) | the ~100 ms decode, most of it never needed | d |
| f | **The open costs what it must** (§3.6): the schema compared by version, the reviews' database opened when asked | ~20 ms a command | a |
| g | **Design and ADR: the change set** (§3.3): scopes, change sets, what replaces `ChangeData`, json-git's side; reviewed with Hakan | — | a |
| h1 | **Status changes on the change set:** `state`, `loop next --claim`, take-over, block, release; what follows read from the change set | the whole-record change, the plan, the read back | g, d |
| h2 | **Task edits, notes and the conversation on the change set** | the same, for edits | h1 |
| h3 | **Sprints, releases, labels, components and settings on the change set** | the same, for the settings | h1 |
| h4 | **The inbox's commands on the change set** | the same, for the inbox | h1 |
| i | **The whole-record path removed from the sidedb store:** no plan over every item, no read back; renumbering moved to after a sync | the old path | h1–h4 |
| j | **One batch per command** (absorbs ATM-1273): the command's writes in one batch behind the `Store` trait; when the store syncs is its own, never inside a write | one transaction a write | h1 |
| k | **Convert in one pass** (§3.8): tasks and links in one batch, no read back; reviews in one batch without settling every review | ~10 s of 12; the reviews' square growth | j |
| l | **Design: the CLI's stores through `atm service`** (§3.7): the calls, the socket's checks (I39), a store that is behind, the fallback; `docs/security-architecture.md` | — | g |
| m1 | ~~**The service answers store calls** for its projects over its socket~~ (skipped, §3.7) | — | l, i |
| m2 | ~~**The CLI uses the service when it runs**, its own open store otherwise~~ (skipped, §3.7) | every command's cold open | m1 |
| n | **`task list` reads only what it prints** | the list's record building | e |
| o | **The benchmark's guards in CI** (§3.9): budgets at 10,000 tasks on both stores, the full-read guard green | regressions | i, n |
| p | **`bench.mjs --dashboard` fixed:** its fake server lacks today's routes (404s) | a broken benchmark | — |
| q | **Requests to sidedb** (its inbox, as before): import throughput (~380 µs an item, ~590 µs a link), links to items created in the same import, the speed of a feed read from the start | sidedb's share | a |
| r | **ATM-1090's numbers in `docs/`** from the benchmark after o, and ATM-1073's analysis on them | — | o |

ATM-1273 (one batch per change) becomes task j. ATM-1274 (the server's handles sync only when atm asks) is undone by
ATM-1307: when and how a store syncs is the store's own, and nothing above the `Store` traits knows it but the one
call that brings a store up to date (`sync()`). ATM-1090 and ATM-1073 wait on o.
