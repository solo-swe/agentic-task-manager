+++
id = "01a2608e-e4f5-768c-949a-3df0e22f33ea"
number = 288
title = "Other projects' task lookups through the runtime"
status = "approved"
tasks = ["ATM-928"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T15:25:07Z
updated = 2026-12-10T16:41:46Z
+++

Other projects' task lookups through the runtime (ATM-928).

What to check:
- `foreign.rs`: the cache is `ForeignProjectCache`, held by `AtmRuntime` (`runtime.rs`).
  - A runtime on a state folder's files (`AtmRuntime::of`, so `of_project` for a project opened without one) shares that folder's cache, one per folder in the process, as before.
  - `AtmRuntime::new` (a memory runtime) has its own.
  - The registry is `runtime.workspaces()` with their stamps; projects are cached by address and opened with `runtime.open_project`.
  - The freshness rules are unchanged (§5 of docs/cross-project-freshness-design.md); the expiry is the cache's (`ForeignProjectCache::new`).
  - `named_by`'s memo moved into it, keyed by address.
- The rules (`atm_common::rules::unfinished_dependencies`) take the lookup as a parameter: a function from a `ForeignReference` to a `ForeignDependency { met, status }`.
  - The `FOREIGN_STATUS` global, `set_foreign_status` and `foreign::install` (run on every project open) are gone.
  - The lookup is passed beside the archive's where the rules run: `change_status`/`check_guards`, `loop_order`/`next_task`, `view_task`, `check_data`/`check_task`, `newly_ready`, `apply_resolutions`, `todo_order`.
  - Each caller builds it once from `AtmRuntime::of_project(project)`, before `project.change`.
- `status`, `label` and `version` take the runtime. `Lookup::of(project)`, `find_uuid(project, uuid)` and `resolve_in_other_project(project, key)` take the project asking, which they never search (compared by address).
- `ForeignReference` (atm-common `ids.rs`): `<project id>:<UUID>`, parsed. `is_foreign_reference` parses one, and `ForeignTasks` is keyed by it.
- Tests:
  - `foreign/tests.rs` and `project/references/tests.rs` run on `MemoryRuntime`, and `TestStateFolder`, `TEST_HOME` and `TEST_FRESH_FOR` are gone. The cases: found, missing, unregistered, a folder gone, archived or skipped there, a shared key, a change on the next use, the expiry, the registry's stamps, one cache per state folder, `named_by`, and a dependency in another project by reference, UUID or key.
  - New table rows for another project's task in the rules, the state machine and `atm doctor`'s check.
- Behavior:
  - A unit test's project no longer reads the user's state folder.
  - A `:` reference with no task UUID is no longer looked up as another project's (the rules already treated it as this project's).
  - A found task without a UUID is refused rather than stored as a broken reference; this can't happen in a keys-format project.

Checks: clippy clean, 1916 unit tests, 199 integration tests, repository checks 838, the CLI suite (see the commit's run).
