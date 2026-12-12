+++
id = "01a263b8-66db-77b8-9f47-740a3218cc94"
number = 312
title = "atm-db and atm-fs unit-tested case by case, one git runner, the watcher and lock adapters"
status = "approved"
tasks = ["ATM-949"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T06:09:19Z
updated = 2026-12-11T06:10:35Z
+++

ATM-949: atm-db and atm-fs unit-tested case by case, with their system parts on the adapter allowlist.

What to check:

- **One git runner** (atm-fs `git`): `GitCommands` is the seam, `SystemGit` the only code that starts git (the I24 check names only it), and `Git` the handle every store is given, with its own remembered `rev-parse` answers instead of a process-wide cache. atm-vcs's `GitVcs` and atm-db's `Paths` carry one. The folder functions (`find_paths`, `project_root`, `main_worktree`, the registry's add and remove, `open_store`) take the git they run. Production passes `Git::system()`; unit tests pass a `ScriptedGit` (feature `scripted-git`) and read back what was asked.
- **Store trait**: `inbox`, `exists`, `create`, `stamp`, `working_copies`, `copy_tasks` and `copy_store` are now required. Every store overrode them, so the default bodies were dead code.
- **Watcher**: `watch.rs` keeps `burst_counts` (missed events always count, otherwise any change, or the changed paths the filter keeps), now unit-tested. `watch/watcher.rs` is the adapter.
- **Lock**: `lock/system.rs` (the host name, whether a pid is alive, the SIGTERM release) is an adapter. `lock_is_stale` is given the host and a liveness check. A new integration test stops a lock holder with SIGTERM and sees its lock released.
- **New cases**: migrate in git (`git mv`, a failing mv, what each migration stages), odd phases, the root in git (top level, a submodule using its superproject's tasks, the main worktree), the merge driver's setup, a malformed task read tolerantly, the registry's adoption while the list is locked.
- **Not covered**: the finish-times migration doesn't stage the task file (its message doesn't say "staged" either). I left that behavior as it was and recorded it in the test's doc comment.

Coverage now: atm-db 97.65% (was 94.62%), atm-fs 96.24% (was 79.25%). The floors are raised, atm-lib's to 98.73%. `cargo make coverage-combined` runs every adapter line.
