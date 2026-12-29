# The sidedb benchmark: sidedb against the task files

ATM-1090 and ATM-1301. The same generated tasks on the task files (`tasks.json`, shared by committing it) and on
sidedb (shared by `atm sync`), each project with a bare remote, measured by `tests/scripts/bench.mjs --stores` on a
release atm (`cargo make bench-stores`). These numbers feed ATM-1073, the analysis of sidedb as the default store.

Measured on 2026-12-25, atm 0.52.0 with sidedb 0.7.0, after the lean-commands tasks
([docs/lean-commands-design.md](lean-commands-design.md)), ATM-1328 and ATM-1329, on an AMD Ryzen 9 9955HX under
Linux.
Each time is the whole `atm` process, as a person or an agent waits for it, the median of three (of six for a status
change).

## The numbers

| Tasks | Store | Convert | Status change | List | Search | One task | Edit | Share | Clone | Remote |
|---|---|---|---|---|---|---|---|---|---|---|
| 1,000 | files | – | 0.05 s | 0.03 s | 0.04 s | 0.02 s | 0.05 s | 0.08 s | 1.9 MB | 0.4 MB |
| 1,000 | sidedb | 1.30 s | 0.03 s | 0.10 s | 0.02 s | 0.02 s | 0.02 s | 0.13 s | 22.0 MB | 1.3 MB |
| 10,000 | files | – | 0.65 s | 0.51 s | 0.56 s | 0.22 s | 0.62 s | 0.81 s | 18.4 MB | 4.0 MB |
| 10,000 | sidedb | 12.81 s | 0.05 s | 0.92 s | 0.04 s | 0.03 s | 0.03 s | 0.75 s | 112.1 MB | 11.9 MB |
| 50,000 | files | – | 3.24 s | 3.86 s | 4.30 s | 1.10 s | 3.19 s | 4.33 s | 91.7 MB | 20.1 MB |
| 50,000 | sidedb | 64.49 s | 0.10 s | 5.84 s | 0.15 s | 0.09 s | 0.09 s | 3.47 s | 518.6 MB | 61.7 MB |

- **Convert:** `atm db convert --to sidedb` from the task files.
- **Status change:** `atm task state` to in progress, then to done.
- **List** and **Search:** `atm task list --json`, and with `--search` for one task's number (the generated tasks
  share six words, so a word of theirs would find every task).
- **One task:** `atm task details`. **Edit:** `atm task edit --priority`.
- **Share:** a note, then what carries it to the remote: a commit of `tasks.json` and a push, or `atm sync`.
- **Clone:** the clone's git folder and task folder together. **Remote:** the bare remote's objects.

The table is from ATM-1329. It was measured after these changes:
- atm writes its imports in batches of 1,000 lines and reads tasks by ID in batches of 500 (ATM-1301: one query
  listing every task's ID had gone past SQLite's limit of variables in a statement).
- A search no longer reads every task to name its matches (ATM-1328). Before that, the search was of a word every
  generated task has, and it took 2.17 s at 10,000 tasks and 19.12 s at 50,000 on sidedb. sidedb ranks every match
  again for each page it answers, so a scan of every match in its pages of 1,000 grew with the square of the
  matches. atm now asks for pages of 10,000 when it reads every match.
- A command about a few tasks no longer reads every task for the project's settings and vocabulary (ATM-1329). The
  store answers them, and the tasks a command names, on their own. That took a search from 0.65 s to 0.04 s at
  10,000 tasks, and from 3.23 s to 0.15 s at 50,000.

On 2026-12-29, sidedb 0.8.0, after the sprint's store work (the DAOs, the writes through the writer, the archive's
own DAO), at 10,000 tasks only, two runs alike:

| Tasks | Store | Convert | Status change | List | Search | One task | Edit | Share | Clone | Remote |
|---|---|---|---|---|---|---|---|---|---|---|
| 10,000 | files | – | 1.16 s | 0.49 s | 0.40 s | 0.34 s | 0.79 s | 0.99 s | 18.4 MB | 4.0 MB |
| 10,000 | sidedb | 17.05 s | 0.20 s | 1.16 s | 0.05 s | 0.05 s | 0.11 s | 0.23 s | 99.7 MB | 11.6 MB |

Writes got slower on both stores (a status change four times on sidedb, nearly twice on the files), and sharing
faster on sidedb. After ATM-1402, the same day:

| Tasks | Store | Convert | Status change | List | Search | One task | Edit | Share | Clone | Remote |
|---|---|---|---|---|---|---|---|---|---|---|
| 10,000 | files | – | 0.70 s | 0.31 s | 0.28 s | 0.23 s | 0.62 s | 0.86 s | 18.4 MB | 4.0 MB |
| 10,000 | sidedb | 17.89 s | 0.13 s | 1.17 s | 0.05 s | 0.05 s | 0.09 s | 0.17 s | 99.7 MB | 11.6 MB |

On the files, a write had worked out its changes by looking each task up in a list (quadratic), a query by a task's
collection read every task whole, and a status change read the task file again for the project's key; each is gone.
On sidedb, a command synced at its end when a sync was due, and while the clone kept no review database, every
command synced the whole repository when it opened the review store; no command syncs now, only `atm sync` and the
service. What follows is of the 2026-12-25 numbers.

## What they say

- **A command about one task is sidedb's:** at 10,000 tasks:

  | Command | sidedb | Task files |
  |---|---|---|
  | Status change | 0.05 s | 0.65 s |
  | A task's details | 0.03 s | 0.22 s |
  | An edit | 0.03 s | 0.62 s |

  Its time hardly grows with the project: 0.03 s at 1,000 tasks and 0.10 s at 50,000, against 3.24 s on the files,
  where the files store parses the whole file for each command.
- **A search is sidedb's:** 0.04 s against 0.56 s at 10,000 tasks, and 0.15 s against 4.30 s at 50,000.
- **Reading every task is the files':** the list takes 0.92 s on sidedb against 0.51 s at 10,000 tasks, and 5.84 s
  against 3.86 s at 50,000.
- **Sharing is sidedb's at scale:** about even at 10,000 tasks (0.75 s against 0.81 s), and 3.47 s against 4.33 s at
  50,000.
- **Space is the files':** sidedb's clone takes about six times the files' (113 MB against 18 MB at 10,000 tasks,
  518 MB against 92 MB at 50,000) and its remote three times (12.4 MB against 4.0 MB, 61.7 MB against 20.1 MB).
- **Converting** takes 13 s for 10,000 tasks and 65 s for 50,000, once per project. It shows its progress as it
  goes (ATM-1374): the tasks, the inbox items and the reviews it has moved, each of its total, written 500 at a time
  (14.3 s for 10,000 tasks so).
- **`atm project status`** reads every task. On sidedb at 10,000 tasks it took 2.78 s; ATM-1330 brought it to 1.78 s,
  measured with `ATM_TIMINGS=1` (the table doesn't measure it):
  - Its forecast no longer looks up where every task's commit is (0.53 s).
  - A page works out its sprints once, not twice.
  
  Of what is left:
  - 0.59 s is reading the tasks.
  - About 0.95 s is working out sprints from phases, four times. The generated tasks are an unmigrated project's,
    in phases with no sprints; a project with sprints skips that work.

Against the targets of the lean-commands design (§4, a release atm on 10,000 tasks, without the service): a status
change, a task's details and a search are within reach (0.05 s, 0.03 s and 0.04 s for the whole process, against 30 ms
and 20 ms for the command). The list (0.92 s against 300 ms) and the conversion (13 s against 2 s) are not yet.
