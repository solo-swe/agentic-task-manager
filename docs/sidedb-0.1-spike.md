# Spike: sidedb 0.1 carries atm's data (ATM-1108)

[ATM-1065's spike](item-store-spike.md) put Loro through what sidedb's design needed. sidedb 0.1.0 is now on
crates.io, and it does more than [atm on sidedb](git-ref-store-design.md) assumed. This spike puts the released crate
through what atm needs from it, on Linux and on Windows, before the design's next round and ADR-017 (ATM-1076).

**Result: go.** Everything atm relies on held, on both systems:
- atm's kinds fit a sidedb schema;
- "ready" is computed by sidedb and can be queried;
- two clones' writes merge, with atm's rule deciding a conflicting status;
- another process's write reaches a watcher in under 100 ms;
- a clone on an older schema keeps working beside a newer one;
- 10,000 tasks are queried in about a millisecond.

It also changes five things in the design (*What it changes*, below), and finds one cost to raise with sidedb: on
Windows, a first push of 10,000 items takes a minute.

- **sidedb:** `sidedb` 0.1.0 from crates.io (`=0.1.0`), which pins `loro` 1.21.1 and bundles SQLite through
  `rusqlite` 0.44. Rust 1.99.0, the same toolchain atm pins.
- **Measured:**
  - **Linux:** a developer machine, release build, two runs that agreed within 10%.
  - **Windows:** the Windows 11 VM (8 cores, Defender's real-time protection on), the same code cross-compiled with
    cargo-xwin, and git from git-for-windows' MinGit 2.56.1, unzipped for the run and checked against its published
    SHA-256.
  - **macOS:** not run here, as no Mac is at hand. sidedb's own CI runs its tests on `macos-15`, `ubuntu-24.04` and
    `windows-2025`.
- **The code:** about 530 lines in [`spikes/sidedb-0.1/`](../spikes/sidedb-0.1/), a workspace of its own that CI never
  builds. `cargo run --release --manifest-path spikes/sidedb-0.1/Cargo.toml -- <an empty folder>` runs it again.

## What it tried

One program, nine sections. Each makes what it needs:
- a bare remote and two clones of it;
- for the server section, a store shared by threads.

```mermaid
flowchart LR
  subgraph clone_a["clone a (Ada)"]
    SA["Store<br/>open_in_repository(a, 'atm', schema)"]
  end
  subgraph clone_b["clone b (Bo)"]
    SB["Store<br/>open_in_repository(b, 'atm', schema)"]
  end
  SA -- "GitTransport::for_database<br/>push, fetch" --> R[("remote.git<br/>refs/sidedb/db/atm")]
  SB -- "push, fetch" --> R
  P["another process<br/>(the spike run again)"] -- "put" --> SA
  SA -- "changes(after cursor)" --> W["the change feed"]
```

**The schema** ([`src/model.rs`](../spikes/sidedb-0.1/src/model.rs)) is [§2.1's kinds](git-ref-store-design.md#21-the-kinds):
- task, sprint, inbox item, review, round and comment;
- the fields atm filters on are indexed, and its texts are searched;
- the links of §2.1 (`depends_on`, `in`, `from`, `about`, `of`, `on`, `reply_to`);
- a task's description and a comment's body are Loro text, and a task's notes a list.

"Ready" is a derived field written in CEL, sidedb's expression language:

```text
has(item.fields.status) && item.fields.status == 'todo' &&
!neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted &&
  !(has(n.item.fields.status) && n.item.fields.status == 'done'))
```

**atm's rule for a status set apart** is a `Hook`. Its `resolve` gets each concurrent write after a merge and returns
the changes that settle it: the later status in atm's order wins (to do, in progress, blocked, in review, skipped,
done).

## What held

| § | What | What it did | Held |
|---|---|---|---|
| 1 | **atm's kinds** | Two tasks, one depending on the other; a sprint; a review, its round, a comment and a reply; two notes on a task. Ready is `[ATM-1]`; once ATM-1 is done, `[ATM-2]`: ATM-2 is derived again as ATM-1's neighbor, with no code of atm's. Search finds the description's words. | yes |
| 2 | **Sync through git** | a pushes its 7 items, b pulls them. The remote gets `refs/sidedb/db/atm` beside `refs/heads/main`, and nothing in any branch. | yes |
| 3 | **Writes made apart** | a sets ATM-2 in progress while b sets it done; a prefixes ATM-1's description while b appends to it; both create a task keyed ATM-3. b's merge reports the one concurrent write, `status`, with both values and the one Loro kept: `in_progress` in one run, `done` in the other. The hook makes it `done` on both clones. Both edits to the description are kept: `"Ada's start. The middle. Bo's end."`. The clashing keys are two tasks, not a concurrent write: atm finds them with a query and renumbers one. | yes |
| 4 | **The change feed** | A cursor taken, then another process writes a task to the same clone: `changes(after cursor)` returns it 92 to 94 ms after that process's write returned, on Linux and Windows alike (sidedb checks for other processes' writes every 100 ms). | yes |
| 5 | **History and undo** | ATM-1's 7 commits, each with its author (from the clone's git config), its time and the fields it changed, Bo's edit among Ada's. `revert_item` to its first commit restores the whole item as it was then. | yes, see *What it changes* 3 |
| 8 | **A newer atm on one machine** | a opens with a second schema version that adds `due` by a lens, sets it and pushes. b, still on the first schema, syncs, reads `due`, renames the task, and pushes. Setting `due` on b is refused (`kind task has no field due`). Back on a, the task has b's name and a's `due`, and a query on `due` finds it. | yes |
| 9 | **Sync on a schedule** | `sync_through` with a 5-second interval on both clones, then only `sync_if_due` calls: a's write is pushed by the call right after it, and b has it 3.9 to 5.5 s later. | yes |
| 6 | **10,000 tasks** | Below. | yes |
| 7 | **In an async server** | One store behind a mutex, 200 requests (50 writes, 150 queries) through tokio's `spawn_blocking`, and a watch on a thread of its own with its own store: the watch saw all 50 new tasks. | yes |

## Measured

| | Linux | Windows VM |
|---|---|---|
| Sync of 7 items (§2): push, then pull | 25 ms, 32 ms | 760 ms, 850 ms |
| 10,000 tasks written in one `put_all` | 1.0 to 1.1 s | 2.0 s |
| 1,000 links, one write each | 0.37 s | 1.3 s |
| Open the store again | 8 to 10 ms | 105 ms |
| Query `status = todo` (2,000) | 1.4 ms | 2.0 ms |
| Query `ready` (1,001, from a chain of 1,000 dependencies) | 0.4 ms | 0.7 ms |
| Load those 2,000 tasks | 42 to 46 ms | 86 ms |
| Full-text search | 0.4 ms | 0.8 ms |
| One status change | 0.4 ms | 1.2 ms |
| First push of the 10,000 | 1.2 s | **60 s** |
| Push of one change, among 10,000 | 0.24 s | **2.7 s** |
| The remote, after `git gc` | 3.1 MB | 2.9 MB |
| The local store | 26 MB | 26 MB |
| 200 requests in the server (§7) | 20 ms | 89 ms |

- **Everything in the store is fast on both.** Writes, queries, search and loading cost at most twice as much on
  Windows.
- **Git is what Windows makes slow.** The spike counted git's processes: 318 for all nine sections, none per item. A
  sync starts about 10 to 15, whatever the number of items.
- **The first push** writes each changed document to a temporary file (`.git/sidedb/work-*`) before one
  `git hash-object --stdin-paths` hashes them all: 10,000 files, each scanned by Defender. That is the likely cause of
  the 60 s, and a cost sidedb could avoid by streaming the blobs to git (`git fast-import`), with no files.
- **A push of one change** reads and writes the whole tree's index (`ls-tree -r`, `read-tree`, `write-tree`), so it
  grows with the database: 0.24 s on Linux and 2.7 s on Windows at 10,000 items.
- **For atm, both are bearable today.** This project has about 1,100 tasks, so its conversion's first push would take
  about 6 s on Windows. Pushes run in the background, as no command waits for the network
  ([§2.2](git-ref-store-design.md#22-the-parts-adr-013)). Both are worth raising with sidedb before a project of
  10,000 tasks meets them.

## What it changes in the design

1. **sidedb's layout, not ours.** The data ref is `refs/sidedb/db/<name>`, and the local store is sidedb's own
   (`.git/sidedb/<hash>/`, shared by a clone's worktrees, never committed). The design's `refs/atm/data` and
   `.git/atm/items.sqlite` go. atm opens the database named `atm`. The remote is
   `git config sidedb.atm.remote`, and `sidedb.atm.sync manual` turns the schedule off.
2. **Sync is sidedb's schedule, run by whoever calls the store.** `sync_through` attaches a transport and a policy
   (every minute and 5 s after a write by default, backing off to 15 minutes while offline). The schedule is kept in
   the store, so two processes never sync at once.
   - **No background threads:** sidedb syncs only when a process calls the store.
   - **What runs it:** `atm service` keeps a watch, or calls `sync_if_due`, for each project on sidedb, which makes
     it the background sync of [§2.2](git-ref-store-design.md#22-the-parts-adr-013).
   - **When the service isn't running:** a command's own call pushes its write, and pulls when a sync is due.
   - **`atm sync`:** `store.sync()`.
3. **Undo is per field, not `revert_item`.** `revert_item` restores the whole item, so undoing a rename would also
   undo the status change made after it. atm's undo of one change reads the commit's changed fields from the history,
   and writes their earlier values. `revert_to` stays for restoring a whole project from a past push.
4. **A clashing key isn't a concurrent write.** Two tasks keyed ATM-3 are two items. atm finds a clash with a query on
   `key` after a pull, and ADR-009's renumbering applies a rule every clone applies alike: the higher item ID takes
   the next free number.
5. **The author is atm's actor.** sidedb records the clone's git user, so an agent's writes would show as the
   person's. atm opens its stores `with_author` the actor it already resolves (an agent's session, or the person).
   sidedb calls the author a claim, not proof, the same as `tasks.json`'s `created_by` today.

What it confirms, beyond those five:
- **"Ready" and "blocked" are sidedb's,** as CEL in the schema. They are computed again for a task's neighbors when
  one changes, and can be queried, so lists of ready tasks come straight from the index.
- **Upgrades don't need every machine at once.** A clone on an older atm reads, keeps and passes on the fields it
  doesn't know, and is refused only when it tries to write one. That refusal should tell its user to upgrade.
- **The change feed** can replace the file watchers, `ETag`s and the dashboard's polling: under 100 ms from a write in
  another process.
- **In atm-api,** a store per project behind a mutex, called through `spawn_blocking`, and a watch thread per
  project, are enough.

## What it didn't cover

- **macOS:** not run here. sidedb's CI runs its tests on `macos-15`. A run on a Mac belongs to ATM-1089.
- **`FolderTransport`,** history trimming at 1 MiB, and lens conversions of a field's type.
- **A native Windows machine:** the VM's figures, with Defender on, are what a developer's Windows machine and CI's
  runner are likely to be near, but were not compared with one.
- **Many replicas and long histories:** two clones, and items with a few changes each.

## For sidedb (proposed, to file with the user's go-ahead)

1. **A first push without temporary files:** stream the documents to git (`git fast-import`, or
   `hash-object --stdin` for each, through one process), so Windows doesn't scan 10,000 new files.
2. **A push of one change in constant time:** build the commit's tree from the listed tree and the changed folders
   only (`mktree` for each changed folder), rather than an index of every item.
