# Analysis: sidedb as the default store for new projects (ATM-1073)

Question 8 of [atm on sidedb](git-ref-store-design.md#6-open-questions-for-review), settled by Hakan on 2026-12-15:
decide once the integration is done, with an analysis; with no issues found, new projects get sidedb
(`store = sidedb`, `reviews = sidedb`). Written on 2026-12-27, atm 0.52.0 with sidedb 0.7.0.

## The answer

**Not yet.** sidedb is faster where a person or an agent waits (a command about one task, a search), its merges
are covered case by case, and this repository has run on it since 2026-12-26 with nothing lost. But the analysis
found four issues, each now a task, and the dogfooding is shorter than the sprint the question asked for. The default
waits for them (§8).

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
`atm sync` after each.

What it found:
- **The dashboard's slow tabs** (§1), fixed in ATM-1364 and ATM-1366.
- **A review whose round commit isn't in a clone** failed with git's own words on the Mac; it now says to fetch it
  (ATM-1365).
- **`atm doctor` reports every inbox item as broken:** checked against the tasks' vocabulary, each item "needs a
  'type'" and its status (`injected`, `discarded`) "is not one of the project's statuses", about 80 errors on this
  repository. The items are right; the check is wrong (§8, issue 1).
- **Tests that read this repository's own task files** failed once the files were gone (removed in ATM-1279).

It ran a day and a half, not the sprint the question asked for (§8, issue 4).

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

## 6. What a user loses

- **Task data readable in plain git:** the task files are JSON on the branch, diffed and reviewed with the code. On
  sidedb, the data is on its own ref, in sidedb's documents; only atm reads it.
- **What covers it:** `atm db convert --to json-git` writes everything back as task files, with nothing lost, and
  the ref stays on the remote. `atm task details`, `atm task history` and the dashboard read it.
- **Space:** a sidedb clone takes about six times the task files' (113 MB against 18 MB at 10,000 tasks), its remote
  three times.
- **A one-time conversion** for a large project: 13 s at 10,000 tasks, 65 s at 50,000.

## 7. The change, once the issues are settled

- `atm db init` writes `store = sidedb` and `reviews = sidedb` into a new project's configuration, after checking the
  remote takes the data ref (§8, issue 2); one that refuses it gets the task files, and is told why.
- **Not `DEFAULT_STORE`:** it is also what an existing project that names no store opens with (`stores::store_key`).
  Changing it would move every such project to sidedb without a conversion. Existing projects stay on what they use,
  and `atm db convert` moves them.

## 8. The issues, as tasks

1. **`atm doctor` checks inbox items against the tasks' vocabulary** on sidedb: each item is reported without a
   type, its status unknown. Each collection must be checked against its own vocabulary (ATM-1371).
2. **A remote that refuses the data ref** looks like being offline, and `atm db init` doesn't check for it. The sync
   status must name a refusal apart from offline and say what to do (ATM-1372). With sidedb as the default, init
   must try the remote first and fall back to the task files.
3. **A page's first load:** ATM-1352 and ATM-1354, already in this sprint.
4. **The dogfooding's length:** a sprint on sidedb, the next one, before the default changes.
