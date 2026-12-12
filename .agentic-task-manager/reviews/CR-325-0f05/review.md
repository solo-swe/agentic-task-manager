+++
id = "01a264d5-c4d2-776d-a8b1-404a07fb0f05"
number = 325
title = "What atm keeps for its user in atm-db stores, parts of the runtime"
status = "approved"
tasks = ["ATM-959"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T11:21:00Z
updated = 2026-12-11T15:05:09Z
+++

ATM-959: what atm keeps for its user is kept by atm-db stores that are parts of the runtime. Nothing above atm-db names a path in the state folder any more.

**What to check**

- **New stores in atm-db.** Each store names what it keeps, and each has a file backend and a memory backend. Every store's tests run the same contract on both backends.
  - `DraftStore`: your drafts on reviews.
  - `WatchStore`: the review watches' cursor, inbox, leases, reminder and commit files.
  - `ServerRecordStore`: the dashboard server's record.
- **On disk, nothing changes.** The file backends keep the same file names and folders as before: `drafts`, `watches` and `server.json`. An older shared lease is still honored, and an older cursor without a written time gets its file's time.
- **The types moved to atm-common.** These are `review_draft` (`Draft`, `DraftId`, `Place`, `DraftList`) and `review_watch` (`WatchCursor`, `WatchReader`, `WatchReminder`). The front ends import them from there.
- **The runtime.**
  - `AtmRuntime` has `with_drafts`, `with_watches` and `with_server_record`.
  - `ProjectRuntime` has `workspace_store`, `draft_store` and `watch_store`.
  - The server record is reached through `AtmRuntime` only.
  - `MemoryRuntime` shares one memory store of each kind across every runtime it builds.
- **atm-lib.** `review_drafts` and `review_listen` work through the stores, and the `_in` variants are gone. `submit_decision_with` is merged into `submit_decision`.
- **The service and the server.** atm-api's server keeps its record, and forgets only its own, through the runtime. atm-cli's `DashboardService` reads and removes the record through the runtime.
- **`state_dir()` is gone from `Project` and `ProjectRuntime`.**
  - Joining the default workspace and migrating now go through the workspace store.
  - The agents keep a folder from the configuration, because the harnesses link to the skills' copies there.
  - The places that still take the state folder from the configuration are listed in `docs/layered-architecture.md` §1 and ADR-013 §5. `dashboard/tests/checks/state-folder.test.ts` checks that list.

**Verification**

- clippy is clean.
- Unit coverage is 100% in every crate.
- All 2787 tests in the full nextest pass.
- The CLI suite passes.
