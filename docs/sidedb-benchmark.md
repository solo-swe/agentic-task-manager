# The sidedb benchmark: sidedb against the task files

ATM-1090 and ATM-1301. The same generated tasks on the task files (`tasks.json`, shared by committing it) and on
sidedb (shared by `atm sync`), each project with a bare remote, measured by `tests/scripts/bench.mjs --stores` on a
release atm (`cargo make bench-stores`). These numbers feed ATM-1073, the analysis of sidedb as the default store.

Measured on 2026-12-25, atm 0.52.0 with sidedb 0.7.0, after the lean-commands tasks
([docs/lean-commands-design.md](lean-commands-design.md)) and ATM-1328, on an AMD Ryzen 9 9955HX under Linux.
Each time is the whole `atm` process, as a person or an agent waits for it, the median of three (of six for a status
change).

## The numbers

| Tasks | Store | Convert | Status change | List | Search | One task | Edit | Share | Clone | Remote |
|---|---|---|---|---|---|---|---|---|---|---|
| 1,000 | files | – | 0.06 s | 0.04 s | 0.04 s | 0.02 s | 0.06 s | 0.08 s | 1.9 MB | 0.4 MB |
| 1,000 | sidedb | 1.33 s | 0.03 s | 0.10 s | 0.16 s | 0.03 s | 0.03 s | 0.13 s | 22.0 MB | 1.3 MB |
| 10,000 | files | – | 0.80 s | 0.50 s | 0.56 s | 0.21 s | 0.63 s | 0.83 s | 18.4 MB | 4.0 MB |
| 10,000 | sidedb | 12.78 s | 0.04 s | 0.91 s | 0.65 s | 0.03 s | 0.03 s | 0.74 s | 112.9 MB | 12.4 MB |
| 50,000 | files | – | 3.46 s | 4.00 s | 4.60 s | 1.13 s | 3.32 s | 4.38 s | 91.7 MB | 20.1 MB |
| 50,000 | sidedb | 64.78 s | 0.10 s | 5.93 s | 3.23 s | 0.09 s | 0.09 s | 3.47 s | 517.7 MB | 61.7 MB |

- **Convert:** `atm db convert --to sidedb` from the task files.
- **Status change:** `atm task state` to in progress, then to done.
- **List** and **Search:** `atm task list --json`, and with `--search` for one task's number (the generated tasks
  share six words, so a word of theirs would find every task).
- **One task:** `atm task details`. **Edit:** `atm task edit --priority`.
- **Share:** a note, then what carries it to the remote: a commit of `tasks.json` and a push, or `atm sync`.
- **Clone:** the clone's git folder and task folder together. **Remote:** the bare remote's objects.

The table is from ATM-1328, after atm wrote its imports in batches of 1,000 lines and read tasks by ID in batches of
500 (ATM-1301: one query listing every task's ID had gone past SQLite's limit of variables in a statement), and once a
search stopped reading every task to name its matches. Before that, the search was of a word every generated task
has, and it took 2.17 s at 10,000 tasks and 19.12 s at 50,000 on sidedb: sidedb ranks every match again for each
page it answers, so a scan of every match in its pages of 1,000 grew with the square of the matches. atm now asks for
pages of 10,000 when it reads every match.

## What they say

- **A command about one task is sidedb's:** at 10,000 tasks a status change takes 0.04 s against 0.80 s, a task's
  details 0.03 s against 0.21 s, an edit 0.03 s against 0.63 s. Its time hardly grows with the project (0.03 s at
  1,000, 0.10 s at 50,000, against 3.46 s on the files), where the files store parses the whole file for each command.
- **Reading every task is the files':** the list takes 0.91 s on sidedb against 0.50 s at 10,000 tasks, 5.93 s against
  4.00 s at 50,000.
- **A search is even at 10,000 tasks and sidedb's at 50,000:** 0.65 s against 0.56 s, then 3.23 s against 4.60 s. Its
  time on sidedb is still the project's settings and vocabulary, which the sidedb store reads with every task
  (`vocabulary()` and `record()` of the store); the search itself and its matches take a few milliseconds.
- **Sharing is sidedb's at scale:** even at 10,000 tasks (0.77 s against 0.84 s), 3.64 s against 4.38 s at 50,000.
- **Space is the files':** sidedb's clone takes about six times the files' (113 MB against 18 MB at 10,000 tasks,
  518 MB against 92 MB at 50,000) and its remote three times (12.4 MB against 4.0 MB, 61.7 MB against 20.1 MB).
- **Converting** takes 13 s for 10,000 tasks and 65 s for 50,000, once per project.

Against the targets of the lean-commands design (§4, a release atm on 10,000 tasks, without the service): a status
change and a task's details are within reach (0.04 s and 0.03 s for the whole process, against 30 ms and 20 ms for the
command); the list (0.91 s against 300 ms), a search (0.65 s) and the conversion (13 s against 2 s) are not yet.
