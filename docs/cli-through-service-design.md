# The CLI's stores through `atm service`

Status: **not taken** (2026-12-25, CR-541). ATM-1294, task l of [the lean-commands design](lean-commands-design.md)
§3.7. A store's cold open is milliseconds, and commands about one task already take 40 to 100 ms on sidedb; what the
service would still speed up, the reads of every task, waits on sidedb's read speed instead, and the files store is
the one projects move from. Not worth a socket, a protocol, a fallback and an invariant. Tasks m1 and m2 are skipped;
the design is kept as a record of what was weighed.

## 1. What it removes

After tasks a to k a command opens its stores itself, cheaply, but cold: every process starts the project from
nothing. At 10,000 tasks on a release atm ([docs/sidedb-benchmark.md](sidedb-benchmark.md)):

| Cold, each command | sidedb | files |
|---|---|---|
| Opening the store (repository, database, schema check, schedule) | ~9 ms | – |
| Opening the reviews' database, when asked for | ~4 ms | – |
| A command over every task (`task list`, `project status`, `loop next`) | 0.9 s, the full read | 0.5 s, the parse |
| A command about one task | 0.04 to 0.10 s | 0.2 to 0.7 s, the parse |

`atm service`, one per user, already holds each project of its workspaces open and current for the dashboard. With
it running, a command asks it for what it reads and gives it what it writes, and none of the above is paid again.

## 2. The shape

**The rules stay in the CLI; the service holds the data.** A command runs as today: it resolves its actor, its working
copy and its clock, opens its project, and runs atm-lib's rules. Only the project's task store differs: where the
service serves the project, the store is a **served store**, an implementation of atm-db's `Store` that forwards each
call to the service and keeps what it got for the rest of the process. Nothing above the `Store` trait knows which one
it has, as nothing knows a store's kind today.

- **Reads** (`settings_record`, `read_tasks`, `tasks_naming`, `tasks_numbered`, `tasks_holding`, `highest_numbered`,
  `ready_tasks`, `search`, `task_page`, `sprint_counts`, `record`, `list_tasks`, the archive's, `task_history`,
  `clashes`, `sync_status`, `stamp`): one call each, answered from the service's open store. A read the trait gives
  by reference is kept in the served store, as the stores keep theirs.
- **The write** (`write_changes`): the closure runs in the CLI, as it runs today under the store's isolation, and its
  change set goes to the service in one call. The service applies it with its own store's `write_changes`, so under
  that store's lock and its checks: a change set whose updates no longer match the tasks (another write landed since
  the scope was read) is refused as a conflict, and the CLI's `retried` reads its scope again and runs the rule again,
  as it does for two processes today.
- **The rest** of the trait: `sync` and `settle` are calls; `write_as` travels with each write (the author the store records);
  `working_copy`, `here`, `branch` and `exists` are facts of the command's own folder, worked out in the CLI as today;
  `create`, `copy_store`, `raw` and `problems` are never served (§4).

The local record (this machine's claims, the waiting entries) stays the CLI's own: it is a file of the clone, written
after the store as today.

**Why the store and not the REST routes:** the routes are the dashboard's requests, one per page action; a CLI command
is a rule over a scope, and every command would need a route of its own. The store's calls are a short, closed list
that every command already goes through, and the rules stay one implementation in one place.

## 3. Which store a call reaches

A call names the project by its ID and by its root folder (canonical), with its config's store line (`store =`). The
service answers only for a project it opened from a workspace's listing whose ID, root and store all match; anything
else is **not served**, and the command opens its own store (§5). So:

- a project in no workspace, a second clone of the same project, another worktree whose store is its own, or a
  project converted since the service opened it: not served, opened by the command;
- the service never opens a project because a command asked for it.

## 4. A store that is behind

The service's store can lag what is on disk: another process wrote without it (a command that fell back, `git pull`
changing `tasks.json`, a sync run elsewhere). The rule: **a read is answered from the store as it is now, never from
an old snapshot.** Before answering, the service compares its store's `stamp()` (every store gives one, and it moves
when the stored data does) with what is stored now, and opens the store afresh when they differ. How a store tells
is its own, behind the trait. A write needs no such step: it is applied under the store's
lock against what is stored, and its before-values catch anything missed.

What the service writes it takes into its open store at once, so the dashboard shows a command's change without
waiting for a file watcher or the feed, and the next command reads it.

`create` (`atm db init`, `convert`), `raw`, `problems`, `copy_store` and `atm doctor`'s reads are never served: they
read or make the store's files themselves, rarely, and gain nothing.

## 5. When the service isn't there

The command opens its own store, as it does today, whenever:

- no service runs, or its socket can't be opened (§6);
- the command runs with `ATM_STATE_DIR` or `ATM_HOME` set (tests, the dev server): it uses no service;
- the service speaks another protocol version (an atm upgraded while it runs; `refresh` restarts it anyway);
- the service answers **not served** for the project (§3);
- the service doesn't answer a call within 2 s (busy or stuck); the command then stops using it for the rest of the
  process.

What the service answers for the store (a conflict, a refused change set, a value too large) is the store's answer and
reaches the command as it would in-process. A connection lost during a write leaves its outcome unknown: the command
reads its scope again and runs the rule again, here or on its own store. As every update carries the values it
replaces and every new task its ID, a change set that did land is refused the second time as a conflict, and the rule
then sees its own result: nothing is written twice.

## 6. Security

**A socket of its own, not corridor's.** The service opens `store.sock` beside `corridor.sock`, in the same 0700
folder, 0600, only for the platform's state folder (never with `ATM_STATE_DIR` or `ATM_HOME` set), removed when it
stops if it is still its own, a stale one replaced, a live one or any other file left alone, exactly as I39 says for
corridor's. Corridor's socket keeps answering the REST router and nothing else: an app connected over SSH reaches the
routes, whose own checks decide every change, never the store calls.

**Who can call:** a process that can open the socket, which only the user's can. Such a process can already open the
store's files and run atm as the user, so the socket gives nothing it lacks. The rules that run in the CLI (who may
act as a person, a review's decisions, the claims) decide in the CLI, as they do today when it opens the store itself;
the service checks only what a store checks.

**What a call can do:**

- name a project the service lists, at its root, with its store (§3); anything else is not served, nothing opened;
- read through the store's reads, and write a change set through the store's `write_changes`, whose checks refuse
  what they refuse in-process (a change set that would move a task between collections, ADR-020; a conflict);
- nothing else: no file named by the caller is read or written, no project opened, no command run.

**What is checked as it comes in:** `atm-protocol`'s new call kinds, decoded strictly (unknown fields refused), a
task ID, project ID and path checked as their types check them, a message within the protocol's size (a read whose
answer would pass it is answered in pages where the store has pages, and is otherwise not served).

`docs/security-architecture.md` gets the invariant with task m1, when its checks exist: the socket, its folder and
modes, the call kinds, the match of §3, and the tests that hold them (a call to a project not listed, at another root
or with another store not served; a change set refused as in-process; the socket's modes; a caller's file never
opened).

## 7. Platforms

Linux and macOS, as corridor's socket. Windows has no socket from atm yet: a command there opens its own stores, as
§5 says, until a named pipe of the same rules is designed.

## 8. To decide in the review

1. **A socket of its own** (§6), rather than the store calls on corridor's socket as §3.7 first said.
2. **Windows falls back** (§7) for now.
3. **The reviews' store** through the service too, in the same tasks, or after them: it has the same cold open
   (~4 ms) and the same full read for a listing.
4. **The 2 s** a command waits for the service before opening its own store.

## 9. Tasks

| | Task | Depends on |
|---|---|---|
| m1 | **The service answers store calls:** `store.sock`, `atm-protocol`'s store calls, the match of §3, the current check of §4 before each read, writes through the store's `write_changes`; the security invariant and its tests | this design, i |
| m2 | **The CLI uses the service when it runs:** the served store in atm-lib's runtime, the fallbacks of §5, the retry after a lost write; the guard and the store benchmark run with a service too | m1 |
