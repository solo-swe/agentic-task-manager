# Analysis: sidedb as the default store for new projects (ATM-1073)

Question 8 of [atm on sidedb](git-ref-store-design.md#6-open-questions-for-review), settled by Hakan on 2026-12-15:
decide once the integration is done, with an analysis; with no issues found, new projects get sidedb
(`store = sidedb`, `reviews = sidedb`). Written on 2026-12-27, atm 0.52.0 with sidedb 0.7.0; updated on 2026-12-29,
sidedb 0.8.0, after the sprint's store work (the DAOs, writes through the writer, the archive's own DAO).

## The answer

**Yes, with the switch checking the remote first (§7).** sidedb is faster where a person or an agent waits (a
command about one task, a search), it removes what the task files cost every project (§6), its merges are covered
case by case, and this repository and sidedb's own have run on it with nothing lost. Of the issues the analysis found
(§8), those that were sidedb's are fixed: `atm doctor` on inbox items (ATM-1371), a remote refusing the data told
apart from being offline (ATM-1372), the conversion's progress (ATM-1374). The two found the same on either store
are fixed too: a tab's page answering only what changed (ATM-1354), and writes slower since they went through the
writer (ATM-1402, found by this update).

## 1. Speed

From [the benchmark](sidedb-benchmark.md) (`cargo make bench-stores --sizes 10000`), the whole `atm` process, at
10,000 tasks, on 2026-12-29 after ATM-1402 and on 2026-12-25 before the sprint's store work:

| | sidedb | Task files | sidedb, 12-25 | Task files, 12-25 |
|---|---|---|---|---|
| Status change | 0.13 s | 0.70 s | 0.05 s | 0.65 s |
| A task's details | 0.05 s | 0.23 s | 0.03 s | 0.22 s |
| An edit | 0.09 s | 0.62 s | 0.03 s | 0.62 s |
| A search | 0.05 s | 0.28 s | 0.04 s | 0.56 s |
| Every task listed | 1.17 s | 0.31 s | 0.92 s | 0.51 s |
| A change shared | 0.17 s | 0.86 s | 0.75 s | 0.81 s |

- **One task and a search are sidedb's,** about six times faster than the files, and its time hardly grows with the
  project: on 2026-12-25 a status change took 0.10 s at 50,000 tasks, against 3.24 s on the files.
- **Writes got slower on both stores** when they went through the writer (read, decide, write): a status change four
  times on sidedb, nearly twice on the files. ATM-1402 brought the files' back to within 0.05 s of 12-25, and
  sidedb's from 0.20 s to 0.13 s, mostly by no longer syncing at a command's end.
- **Sharing is now sidedb's:** 0.17 s against 0.86 s.
- **Reading every task is the files':** 1.17 s against 0.31 s at 10,000 tasks. The lean-commands target is 300 ms.
- **The dashboard, on this repository** (1,330 tasks, 555 reviews), was where it showed. The Timeline took 0.55 s
  and Agents about 1 s until ATM-1364 and ATM-1366 brought them to 16–18 ms and 10–16 ms. The first Timeline after
  the service starts still takes about 350 ms, while the review store fills its copy of the items. Each of the
  Kanban, List, Graph and Progress tabs is now one request (ATM-1352): warm, 114–122 ms for the Kanban tab, whose
  columns are read one after another, 68 ms for the List, about 20 ms for the Graph and Progress tabs. Asking only
  what changed after is ATM-1354.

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
`atm sync` after each, through 2026-12-29 and the rework of how the stores read and write. sidedb's own repository runs its tasks on sidedb too (Hakan, 2026-12-27), a second project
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
  and the conversion, on all three, and all passed. In CI's runs of 2026-12-28 and 2026-12-29 GitHub found no
  macOS runner for the macOS build, and the tests on every platform waited for it, so none ran. Since 2026-12-29
  each platform's tests wait for their own build only (ATM-1279); the sprint's last changes are yet to run on
  macOS.
- **The sync in the background:** the service's watch syncs on the store's interval, and a command syncs when one is
  due (A4, ATM-1082).
- **Offline:** commands read and write the local store as usual; the change goes out at the next sync that works. A
  failed sync is told once, and its recovery once (`a_subscription_is_told_when_a_sync_fails_and_when_the_next_works`,
  on a real clone whose remote goes away and comes back).
- **Windows' git costs:** sidedb's first push of 10,000 items took 57 s there, one loose object per item, and a small
  push 0.8 s. Both are filed with sidedb (SDB-IN-1, SDB-IN-2).

## 5. Hosts that refuse custom refs

sidedb keeps its data on a ref of its own. A remote that refuses custom refs fails every push of it:
- the project works on each machine alone, and nothing is shared;
- the sync status names the refusal apart from being offline, and the dashboard's sync line and `atm sync` say to
  move the project to the task files (ATM-1372; before it, the line said "Offline", as for no network).

`atm db init` doesn't try the remote first, so a new project would find out only at its first sync. The switch must
do so (§7).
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
  commit, a pull and a push (`atm docs shared`). On sidedb a write is shared by `atm sync`, or by the
  service's sync while it runs.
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
- **Space:** a sidedb clone takes about five times the task files' (100 MB against 18 MB at 10,000 tasks), but
  most of it is the clone's local store, which is never pushed. What is shared is three times the files' (11.6 MB
  of git objects against 4.0 MB):

  | 10,000 tasks | Git objects (pushed) | Local store | Task folder | Clone |
  |---|---|---|---|---|
  | Task files | 4.0 MB | – | 14.3 MB (`tasks.json`) | 18.4 MB |
  | sidedb | 11.6 MB | 88.3 MB | – | 99.9 MB |

  (`cargo make bench-stores --sizes 10000`, its last three columns, 2026-12-29.)
- **A one-time conversion** for a large project: 17 s at 10,000 tasks (13 s on 2026-12-25), 65 s at 50,000 then. It
  shows its progress as it goes (ATM-1374).

## 7. The change

- `atm db init` writes `store = sidedb` and `reviews = sidedb` into a new project's configuration, after checking the
  remote takes the data ref (§5); one that refuses it gets the task files, and is told why. A project without a
  remote gets sidedb: it shares nothing either way until it has one.
- **Not `DEFAULT_STORE`:** it is also what an existing project that names no store opens with (`stores::store_key`).
  Changing it would move every such project to sidedb without a conversion. Existing projects stay on what they use,
  and `atm db convert` moves them.

## 8. The issues, as tasks

1. **`atm doctor` checked inbox items against the tasks' vocabulary** on sidedb: each item was reported without a
   type, its status unknown. Fixed: it checks the tasks only (ATM-1371).
2. **A remote that refuses the data ref** looked like being offline. Fixed: the sync status names a refusal apart
   from offline and says what to do (ATM-1372). With sidedb as the default, init tries the remote first and falls
   back to the task files (§7).
3. **A page's first load** was several requests one after another. Each tab is now one request (ATM-1352); asking
   only what changed after is open (ATM-1354), the same on either store.
4. **The conversion's progress:** `atm db convert` showed none. Fixed (ATM-1374).
5. **Writes slower since they go through the writer** (§1): a status change at 10,000 tasks from 0.05 s to 0.20 s
   on sidedb, and from 0.65 s to 1.16 s on the files. Fixed: 0.13 s and 0.70 s (ATM-1402); no command syncs at its
   end any more, syncing is `atm sync` or the service's.
