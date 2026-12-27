# Analysis: sidedb as the default store for new projects (ATM-1073)

Question 8 of [atm on sidedb](git-ref-store-design.md#6-open-questions-for-review), settled by Hakan on 2026-12-15:
decide once the integration is done, with an analysis; with no issues found, new projects get sidedb
(`store = sidedb`, `reviews = sidedb`). Written on 2026-12-27, atm 0.52.0 with sidedb 0.7.0.

## The answer

**Not yet.** sidedb is faster where a person or an agent waits (a command about one task, a search), it removes
what the task files cost every project (§6), its merges are covered case by case, and this repository and sidedb's
own have run on it with nothing lost. But the analysis
found issues, each now a task: one is fixed (ATM-1371), and the default waits for the others (§8).

## 1. Speed

From [the benchmark](sidedb-benchmark.md) (ATM-1090, ATM-1301, ATM-1329), the whole `atm` process, at 10,000 tasks:

| | sidedb | Task files |
|---|---|---|
| Status change | 0.05 s | 0.65 s |
| A task's details | 0.03 s | 0.22 s |
| An edit | 0.03 s | 0.62 s |
| A search | 0.04 s | 0.56 s |
| Every task listed | 0.92 s | 0.51 s |
| A change shared | 0.75 s | 0.81 s |

- **One task and a search are sidedb's,** and its time hardly grows with the project: a status change takes
  0.10 s at 50,000 tasks, against 3.24 s on the files.
- **Reading every task is the files':** 0.92 s against 0.51 s at 10,000 tasks. The lean-commands target is 300 ms.
- **The dashboard, on this repository** (1,330 tasks, 555 reviews), was where it showed. The Timeline took 0.55 s
  and Agents about 1 s until ATM-1364 and ATM-1366 brought them to 16–18 ms and 10–16 ms. The first Timeline after
  the service starts still takes about 350 ms, while the review store fills its copy of the items. A page's first
  load is still several requests (ATM-1352, ATM-1354, open in this sprint).

## 2. Merges

Covered case by case by the store's tests, two replicas syncing (`crates/atm-db/src/sidedb/tests.rs`,
`crates/atm-review/src/sidedb/store/integration_tests.rs`):
- a clash listed by task and settled with a person's value;
- a status set apart on two clones settled by its kind, for each pair of kinds;
- a task taken apart on two clones keeps the earliest take, and a take gets its first heartbeat on both;
- keys given alike on two clones settled alike at the sync that brings them, and a batch that didn't sync renumbers
  nothing;
- reviews opened on two machines before either synced both kept, and a review's summary and comments merged as
  text.

The CLI suite syncs two real clones through a bare remote (`tests/scripts/sync.test.mjs`): a task added in one is in
the other once both sync.

In the dogfooding (§3), two clones worked on the project (a Linux machine and Hakan's Mac), and on 2026-12-27 the
project had no clash to settle (the clashes route, `GET …/projects/<id>/clashes`, answered none).

## 3. Dogfooding

This repository moved to sidedb on 2026-12-26 (ATM-1073's first note): `atm db migrate` rewrote 538 reviews to the
current format, then `atm db convert --to sidedb` moved 1,330 tasks, 78 inbox items and 555 reviews (e038e5c).
Converting there and back with nothing lost is checked on a copy of this repository by CI's "Convert this repository
there and back" step (`tests/scripts/convert-repository.mjs`).

Since then the rest of the sprint has run on it: its tasks started, reviewed and finished through atm, with
`atm sync` after each. sidedb's own repository runs its tasks on sidedb too (Hakan, 2026-12-27), a second project
with other people's habits and another history.

What it found:
- **The dashboard's slow tabs** (§1), fixed in ATM-1364 and ATM-1366.
- **A review whose round commit isn't in a clone** failed with git's own words on the Mac; it now says to fetch it
  (ATM-1365).
- **`atm doctor` reports every inbox item as broken:** checked against the tasks' vocabulary, each item "needs a
  'type'" and its status (`injected`, `discarded`) "is not one of the project's statuses", about 80 errors on this
  repository. The items were right; the check was wrong, and checks the tasks only since ATM-1371.
- **Tests that read this repository's own task files** failed once the files were gone (removed in ATM-1279).

The project's data has been on sidedb since 2026-12-26, but the sprint that built the store, the longest so far, ran
on it piece by piece as each part landed: its tasks' reads and writes, the reviews, the sync and the conversion.
Hakan judged that dogfooding enough (2026-12-27).

## 4. Platforms

- **Linux, macOS and Windows:** CI runs the Rust tests and the CLI suite, which covers the sidedb store, the sync
  and the conversion, on all three. All pass.
- **The sync in the background:** the service's watch syncs on the store's interval, and a command syncs when one is
  due (A4, ATM-1082).
- **Offline:** commands read and write the local store as usual; the change goes out at the next sync that works. A
  failed sync is told once, and its recovery once (`a_subscription_is_told_when_a_sync_fails_and_when_the_next_works`,
  on a real clone whose remote goes away and comes back).
- **Windows' git costs:** sidedb's first push of 10,000 items took 57 s there, one loose object per item, and a small
  push 0.8 s. Both are filed with sidedb (SDB-IN-1, SDB-IN-2).

## 5. Hosts that refuse custom refs

sidedb keeps its data on `refs/sidedb/db/atm`. A remote that refuses custom refs fails every push of it:
- the project works on each machine alone, and nothing is shared;
- the dashboard's sync line says "Offline", as for no network, since `SyncState` has only Synced, Offline and
  NeverSynced. The refusal is in the failure's message, but nothing says to move the project.

`atm db init` doesn't try the remote first, so a new project would find out only at its first sync (§8, issue 2).
What a project there should get is the task files (`store = json-git`), which travel on the branch.

Nothing written meanwhile is lost: two clones that each started the store while the remote couldn't take it, each
adding its own tasks, merge at their syncs once they reach a remote that does, every task on both, with keys
told apart (`tests/scripts/sync.test.mjs`, "two clones that each started the store before either synced").

## 6. What a user gains, and what they lose

What the task files cost every project, and sidedb doesn't (Hakan, 2026-12-27):
- **Agents keep off the data.** `tasks.json` sits in the working tree, and agents, whatever their instructions say,
  sometimes read or edit it directly. sidedb's data is on its own ref, so atm is the only way in.
- **No task commits.** The task files must be committed on purpose, and those commits fill the branch's history
  beside the code's. sidedb's writes never touch the branch.
- **Several people on one sprint without git routines.** On the task files, sharing a start or a status means a
  commit, a pull and a push (`atm docs shared`). On sidedb a write is shared by the store's own sync, in the
  background.
- **No archiving.** The task files grow until `atm db archive` moves finished tasks out; sidedb reads one task
  without reading the rest, so a large project needs none.
- **The schema can change without breaking older versions.** sidedb's lenses translate between schema versions, so
  an older atm keeps reading and writing a project a newer one changed.

What they lose:
- **Task data readable in plain git:** the task files are JSON on the branch, diffed and reviewed with the code. On
  sidedb, the data is on its own ref, in sidedb's documents, read through atm or sidedb's own commands.
- **What covers it:** `atm task details`, `atm task history` and the dashboard read it, and sidedb's command line
  reads and queries it without atm. `atm db convert --to json-git` writes everything back as task files, with
  nothing lost.
- **Space:** a sidedb clone takes about five times the task files' (101 MB against 18 MB at 10,000 tasks), but
  most of it is the clone's local store, which is never pushed. What is shared is three times the files' (12.4 MB
  of git objects against 4.0 MB):

  | 10,000 tasks | Git objects (pushed) | Local store | Task folder | Clone |
  |---|---|---|---|---|
  | Task files | 4.0 MB | – | 14.3 MB (`tasks.json`) | 18.4 MB |
  | sidedb | 12.4 MB | 88.9 MB | – | 101.3 MB |

  (`cargo make bench-stores --sizes 10000`, its last three columns.)
- **A one-time conversion** for a large project: 13 s at 10,000 tasks, 65 s at 50,000. That is fine once it shows
  its progress, which it doesn't yet (ATM-1374).

## 7. The change, once the issues are settled

- `atm db init` writes `store = sidedb` and `reviews = sidedb` into a new project's configuration, after checking the
  remote takes the data ref (§8, issue 2); one that refuses it gets the task files, and is told why.
- **Not `DEFAULT_STORE`:** it is also what an existing project that names no store opens with (`stores::store_key`).
  Changing it would move every such project to sidedb without a conversion. Existing projects stay on what they use,
  and `atm db convert` moves them.

## 8. The issues, as tasks

1. **`atm doctor` checked inbox items against the tasks' vocabulary** on sidedb: each item was reported without a
   type, its status unknown. Fixed: it checks the tasks only (ATM-1371).
2. **A remote that refuses the data ref** looks like being offline, and `atm db init` doesn't check for it. The sync
   status must name a refusal apart from offline and say what to do (ATM-1372). With sidedb as the default, init
   must try the remote first and fall back to the task files.
3. **A page's first load:** ATM-1352 and ATM-1354, already in this sprint.
4. **The conversion's progress:** `atm db convert` shows none (ATM-1374).
