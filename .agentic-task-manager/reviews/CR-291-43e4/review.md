+++
id = "01a260f5-4ef4-76f7-b1aa-1432b07443e4"
number = 291
title = "A project is its parts, opened from its configuration in a ProjectRuntime"
status = "approved"
tasks = ["ATM-929"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T17:16:58Z
updated = 2026-12-10T18:36:54Z
+++

The design agreed on CR-282: every project is made of its parts, the same way, and runs in a narrow view of the atm that opened it. The handoff's "ATM-929" section has the whole account; what to check:

- **`ProjectConfig`** (atm-common `project_config.rs`): key=value only (`ConfigValues`), as `AtmConfig`: `store`, `vcs`, `reviews`, and `root` (where the file scheme found it). Is `root` in the config right, or should the scheme pass it beside?
- **The factories**, each reading its key into a kind of its own crate: atm-db `open_store` (`StoreKind`), atm-vcs `open` (`VcsKind`), atm-review `open::open` (`ReviewStoreKind`, stamped by the runtime's clock). atm-db's `folder_config` is the file scheme's reading of a folder.
- **`Project`** = `ProjectParts` (store, vcs, review store — every project has one) + config + `Arc<dyn ProjectRuntime>` + address. `Project::open(config, runtime, address, tolerant)` and `Project::of_parts`. Gone: `new`, `with_store`, `with_clock`, `with_environment`, `with_vcs`, `with_reviews`, `open(folder)`, `open_tolerant`, `AtmRuntime::of_project`.
- **`ProjectRuntime`** (atm-lib `project/runtime.rs`): clock, environment, state folder, listed workspaces, open a project by address, the foreign cache. Only `AtmRuntime` implements it; `foreign` takes `&dyn ProjectRuntime`.
- **The CLI**: `WorkingFolder` holds its `AtmRuntime` (loaded on first need) and opens folders through it; the watcher, hook, labeler, `db init`, `service` too.
- **Tests**: `MemoryRuntime::open(id)`, its shared `FixedClock`; a memory project's own review store made on first open with the runtime's clock. Tests whose meaning changed are listed in the handoff (a memory project now has a review store; an agent's move to review there needs one).
- **`key_users`** leaves the asking project out by address (it compared folders, so a memory project counted itself).

Behavior changes: a `reviews/` symlink refused on open for every command; the state folder from atm's configuration (its file too) for every command; `reviews = folder` written by `atm db migrate` in a new config file and read (another refused).

Left: ATM-930 (the runtime's workspaces keep open projects); `reviews::store`'s never-failing `Result` for ATM-925.

Checks: clippy clean; unit 1962/1962; integration 199/199; repository checks 838/838; the CLI suite passes.
