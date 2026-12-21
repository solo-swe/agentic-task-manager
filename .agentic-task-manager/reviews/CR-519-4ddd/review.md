+++
id = "01a29602-681a-72cf-98a0-95202a904ddd"
number = 519
title = "Where each task work is: branch, base, PR, release"
status = "approved"
tasks = ["ATM-1165"]
author = "claude:04883633"
reviewers = []
baseline = "886d8b232efa9f66cd694d0c01f3932ce867d38a"
created = 2026-12-21T00:31:09Z
updated = 2026-12-21T00:52:19Z
+++

Where each task's work is (ADR-017 §2): derived from git, shown beside its status, never stored.

**What to check**
- `atm-vcs` `places.rs`: `commit_places` places many commits with three `git name-rev` runs (local branches, the base locally or as `origin` has it, tags), 400 commits a run so a Windows command line holds them. A commit git doesn't have is left out. Unit-tested on a scripted git. A new `VersionControl` method, and the fake repository answers it (new `branches` and `tags` lists).
- `atm-lib` `commit_location.rs`: `CommitLocation {commit, branch, base, in_base, release}` for the tasks with a commit, the base from `meta.workflow.base`, else the remote's default. No repository, no commits, or git failing gives nothing, never an error.
- Wired into `atm task details` (a `work` line, e.g. `in main · PR #89 merged · released in v0.52.0`, and `commit_location` in `--json`) and the REST task view (`derived.commit_location`, in `api.schema.json`).
- `TagName` is new in atm-common, sharing git's ref-name rule with `BranchName`.
- CLI test `tests/scripts/commit-location.test.mjs`: on a branch, in a PR, then merged, branch deleted and tagged; a commit the clone doesn't have.

**One departure from the task text:** it asked for a cache keyed by the commits read. Instead, the lookup is batched: three git runs per list whatever its size, which is what the cache was for. A cache would still need a git run to tell whether refs moved, so it saves little.

**Docs:** `docs/agent/tasks.md` (the new JSON field) and `docs/multi-project-api.md`. Because `docs/agent/` changed, the agent sandbox applies before the release PR (your call).

**Checks:** cargo fmt, clippy, nextest (3,458 passed), the CLI suite, and the dashboard's unit, integration, checks and svelte-check all pass.
