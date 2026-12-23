+++
id = "01a2a028-e7fd-71e1-a1a7-be846a6094bb"
number = 532
title = "The db layer knows no store implementation"
status = "approved"
tasks = ["ATM-1178"]
author = "claude:1e915263"
reviewers = []
baseline = "4b14bb108b97ebadf86a296a005bedced567034e"
created = 2026-12-22T23:49:25Z
updated = 2026-12-23T02:58:08Z
+++

atm-db's generic code no longer knows any store. Git lives only inside jsongit, and the workspaces know nothing of tasks.json.

**What moved where**
- **Project root and main worktree come from version control:** new `atm_vcs::project_root(folder, git)` and `atm_vcs::main_worktree(root, git)`, in `atm-vcs/src/working_copy.rs`, with unit tests on scripted git and an integration test with a real submodule.
- **The config is read at the root**, never by walking upward: `atm_db::project_config(root)`. Removed: `folder_config`, `open_store`, `open_local_record` and `folder_paths`.
- **Each store opens itself from the configuration:** `JsonGitStore::open(config, collection, tolerant, git)`, `JsonGitLocalRecord::open(config, git)` and `SidedbStore::open(config)`. atm-lib's `project.rs` chooses the opener by `StoreKind`. Only jsongit is given git. sidedb's `sync_interval` moved into `sidedb.rs`.
- **`atm-db/src/folder.rs`** keeps only `check_task_folder`, the I6 check every opener runs. jsongit's `paths_at` (was `find_paths`) adds the symlink check on its own files.
- **The registry is given what it needs:**
  - It gets the record and the listed folder (the main worktree) from atm-lib.
  - It no longer reads tasks.json.
  - atm-lib judges which entries are missing: it opens the project, tolerantly, and asks `store().exists()`.
  - `register_if_needed` became `seen_lately` plus `register`.
  - `remove_project` takes the target's readings as paths from atm-lib.
- **`db migrate`** no longer joins the workspace from atm-db: atm-cli calls `join_default_workspace` after a migration that has tasks.

**Behavior changes to check**
1. **Outside git**, the project root is the nearest folder holding `.agentic-task-manager`, as before. The old `docs/tasks.json` legacy lookup upward is dropped, so `atm db migrate` of a `docs/tasks.json` is run from the project's root. The migrate scenario changed accordingly.
2. **Legacy registry adoption (T-501)** keeps an entry whose folder has a task folder, whatever store it uses. It uses the legacy entry's own ID (made unique) and name, instead of reading `meta` from tasks.json.
3. **A missing project** is one that can't be opened at its address, or whose store holds no task data. Malformed data is not missing, so it is never pruned (new tests).
4. **`workspace add-project`** without task data now says "no task data in …" instead of "no tasks.json in …". A malformed project is still added, so the dashboard can show what is wrong (T-377's serve test).
5. **`StoreKind`**, the list of store names a config can choose, stays in `atm_db::open`. Only the names are there: no git, files or sidedb.

**Left as is (jsongit's own detail):** `jsongit/worktrees.rs`, which enumerates worktrees to read each one's tasks.json. sidedb still uses `crate::git::checked_out_branch`.

**Tests**
- clippy is clean.
- Rust: 3668 passed.
- CLI suite: 1089 passed, 0 failed (the refusals "todo" entries were already todo).
- Repository checks: 1104 passed.
