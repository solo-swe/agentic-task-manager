+++
id = "01a2648a-c412-7010-96db-ea8c3f9f5060"
number = 323
title = "Simple multi-user: the person at start and done, overtaken claims, the shared branch workflow (ADR-014)"
status = "approved"
tasks = ["ATM-900"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T09:59:05Z
updated = 2026-12-11T10:10:29Z
+++

ATM-900: simple multi-user, several people on one shared branch.

**Design:** `docs/adr/ADR-014-simple-multi-user.md`. It is ADR-014, not ADR-013 as the task said, because ADR-013 is already taken (stores, addresses and config). It covers the workflow, the person at start and done, problems 1 to 5, and what it leaves to ADR-011 and ADR-012.

Please check:

1. **The person at start and done.**
   - `Person {name, email?}` is new in atm-common.
   - `VersionControl::user()` reads git's `user.name` and `user.email`, through the fake repository and the mock as well. Outside a repository it gives no one: git would answer with the machine's global settings, and there is no working copy. `user_identity` keeps its old fallback to git's name there.
   - A start (`task state … in_progress`, `loop next --claim`) records `started_by_person`, and a done records `completed_by_person`. Nothing is recorded without a user.
   - A new start drops the done's person, and back to to do drops both.
   - The merge driver moves them with the status.
   - `user_identity` now asks `GitVcs::with_git(root, runtime.git()).user()`.
   - Where it shows: the schema, `task details` (`by claude:a (Ana Lima)`, with the email in `--json` only), and the dashboard's actors line.
2. **Problem 4 was checked and needs no fix:** atm never sends back another clone's task. The real gap was a local claim whose task a merge gave to the other start.
   - `drop_overtaken_claims` runs in `expire`: it drops the claims taken in this worktree whose active task has a different named `started_by`.
   - Dropping the claim at once means its lease can't later send the other clone's task back to to do.
   - `overtaken` refuses that agent's own commands on the task (done, block, release, fail, heartbeat) with exit 4 and says whose the task is. A review's moves are not refused, because a review covers its tasks whoever started them.
   - A person can still finish it.
3. **The workflow setting:** `meta.workflow.shared` and `atm project workflow set … --shared true|false`, checked by the vocabulary and shown in the description. Both schemas are updated.
4. **Skills and docs:**
   - A new `atm docs shared` topic.
   - `atm-loop-tasks` and `atm-do-task`: pull before a task, push its start at once, and commit `tasks.json` and push after it ends.
   - `atm-push`: on a shared branch, commit `tasks.json` before the push.
   - **The agent sandbox must run before the release PR.**
5. **Security:** `docs/security-architecture.md` now marks the email as personal data (asset 3), and has an ATM-900 entry.
6. **Tests:**
   - Unit tests: the person from a fake repository (an agent session and a person in a terminal, and no user), overtaken claims (dropped and told, kept in other cases, a person allowed), and the workflow flag.
   - CLI suite, `tests/scripts/shared-branch.test.mjs`: two clones through a bare origin.
     - No task is started twice.
     - A done task with its person reaches the other clone after one push and pull.
     - When two starts race, the newer one wins and the other agent is refused.

**Checks:** all unit tests pass, clippy is clean, coverage is at 100% in every crate, test:checks and svelte-check pass, and the CLI suite passes.
