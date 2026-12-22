+++
id = "01a29d1f-74fe-70ad-ac47-5e539e738512"
number = 524
title = "Claims in a local record of their own, a fourth project part"
status = "approved"
tasks = ["ATM-1079"]
author = "claude:1e915263"
reviewers = []
baseline = "c74e4feb88a1cf11d051ae328b72f03086a3b1be"
created = 2026-12-22T09:40:14Z
updated = 2026-12-22T16:44:08Z
+++

A2c of atm on sidedb, as you answered on the task (option 1): the local record is a fourth project part, `LocalRecord`. The task store no longer reads or writes claims. Nothing a user sees changes: all 3576 Rust tests pass, the CLI suite passes (1085), and clippy is clean.

**What to check**
- **atm-db's `LocalRecord` trait** (`local_record.rs`) has `read`, `working_copies`, `revision`, `subscribe`, and `hold`/`write` for a change. `LocalChange` is the record held for one change: it keeps its lock and is written only if it changed. There are two implementations:
  - `JsonGitLocalRecord` (`jsongit/local.rs`): the claims store, as before.
  - `MemoryLocalRecord` (`memory/local.rs`): for tests, shared by every open of a memory project.
- **One lock, store then local** (`Project::change`):
  - The project holds the local record inside the store's change, after the store's lock, so the lock order stays the task folder's, then the claims store's.
  - The rules get it as `ChangeData::coordination`, as before.
  - The store writes first; the local record is written after it.
  - Nothing is written when the rules fail or the record can't be read (ATM-674's case, now tested at the project).
  - An error the rules defer comes back after both writes.
- **`read_coordination` and `working_copies` left the `Store` trait.** Their readers in atm-lib use `project.local_record()`. The store also no longer:
  - writes claims;
  - stamps claims (`StoreStamp.claims` is none from a store; `Project::stamp` fills it in from the local record's revision);
  - watches the claims folder (`Project::subscribe` merges the store's subscription with the local record's).
- **Tests seed claims on the project, not the store:** `MemoryRuntime::with_claims(id, …)` and `MemoryProject::with_claims` replace `MemoryStore::with_claims`. A memory project's local record lists its store's working copies.
- `docs/layered-architecture.md` §3.2 describes the part.

**Left out, for you to decide**
- **`worker(task)` on the Store** (actor and heartbeat, from your answer) isn't here. The rules still read claims from the local record through `ChangeData::coordination`, as before. On `json-git` the heartbeat lives in the claims store, so the fact combines the task's `started_by` with the local lease. I would build it in ATM-1085 (A7, owner, worker and heartbeat on items), which depends on this task and changes the same rules. Say if you want it in this task instead.
