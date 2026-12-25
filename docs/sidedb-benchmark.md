# The sidedb benchmark: sidedb against the task files

ATM-1090 and ATM-1301. The same generated tasks on the task files (`tasks.json`, shared by committing it) and on
sidedb (shared by `atm sync`), each project with a bare remote, measured by `tests/scripts/bench.mjs --stores` on a
release atm (`cargo make bench-stores`). These numbers feed ATM-1073, the analysis of sidedb as the default store.

Measured on 2026-12-25, atm 0.52.0 with sidedb 0.7.0, after the lean-commands tasks
([docs/lean-commands-design.md](lean-commands-design.md)) up to ATM-1298, on an AMD Ryzen 9 9955HX under Linux.
Each time is the whole `atm` process, as a person or an agent waits for it, the median of three (of six for a status
change).

## The numbers

| Tasks | Store | Convert | Status change | List | Search | One task | Edit | Share | Clone | Remote |
|---|---|---|---|---|---|---|---|---|---|---|
| 1,000 | files | – | 0.05 s | 0.03 s | 0.04 s | 0.02 s | 0.05 s | 0.08 s | 1.9 MB | 0.4 MB |
| 1,000 | sidedb | 1.28 s | 0.05 s | 0.09 s | 0.20 s | 0.02 s | 0.04 s | 0.13 s | 10.9 MB | 1.4 MB |
| 10,000 | files | – | 0.67 s | 0.51 s | 0.64 s | 0.22 s | 0.64 s | 0.84 s | 18.4 MB | 4.0 MB |
| 10,000 | sidedb | 12.97 s | 0.10 s | 0.91 s | 2.17 s | 0.04 s | 0.09 s | 0.77 s | 101.1 MB | 12.5 MB |
| 50,000 | files | – | 3.41 s | 3.98 s | 7.33 s | 1.13 s | 3.29 s | 4.38 s | 91.7 MB | 20.1 MB |
| 50,000 | sidedb | 64.82 s | 0.31 s | 5.94 s | 19.12 s | 0.09 s | 0.31 s | 3.64 s | 497.9 MB | 59.5 MB |

- **Convert:** `atm db convert --to sidedb` from the task files.
- **Status change:** `atm task state` to in progress, then to done.
- **List** and **Search:** `atm task list --json`, and with `--search dashboard`.
- **One task:** `atm task details`. **Edit:** `atm task edit --priority`.
- **Share:** a note, then what carries it to the remote: a commit of `tasks.json` and a push, or `atm sync`.
- **Clone:** the clone's git folder and task folder together. **Remote:** the bare remote's objects.

The 50,000 row is from the same atm a few hours later, once atm wrote its imports in batches of 1,000 lines and read
tasks by ID in batches of 500: before that, one query listing every task's ID went past SQLite's limit of variables
in a statement.

## What they say

- **A command about one task is sidedb's:** at 10,000 tasks a status change takes 0.10 s against 0.67 s, a task's
  details 0.04 s against 0.22 s, an edit 0.09 s against 0.64 s. Its time hardly grows with the project (0.05 s at
  1,000, 0.31 s at 50,000, against 3.41 s on the files), where the files store parses the whole file for each command.
- **Reading every task is the files':** the list takes 0.91 s on sidedb against 0.51 s, and a search 2.17 s against
  0.64 s. At 50,000 tasks the list is 5.94 s against 3.98 s, and the search 19.12 s against 7.33 s: a search grows
  faster than the project on sidedb, the first thing to look into.
- **Sharing is sidedb's at scale:** even at 10,000 tasks (0.77 s against 0.84 s), 3.64 s against 4.38 s at 50,000.
- **Space is the files':** sidedb's clone takes about five times the files' (101 MB against 18 MB at 10,000 tasks,
  498 MB against 92 MB at 50,000) and its remote three times (12.5 MB against 4.0 MB, 59.5 MB against 20.1 MB).
- **Converting** takes 13 s for 10,000 tasks and 65 s for 50,000, once per project.

Against the targets of the lean-commands design (§4, a release atm on 10,000 tasks, without the service): a status
change and a task's details are within reach (0.10 s and 0.04 s for the whole process, against 30 ms and 20 ms for the
command); the list (0.91 s against 300 ms) and the conversion (13 s against 2 s) are not yet.
