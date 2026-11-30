+++
id = "01a22987-cb4a-70cf-a165-83c140e82caa"
number = 189
title = "ATM-786: later rounds keep only the review’s own commits"
status = "approved"
tasks = ["ATM-786"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-29T22:58:14Z
updated = 2026-11-30T01:55:53Z
+++

IN-4: a review's later rounds showed other work. The cause: a later range round is recorded from where the round before ended to the new head (ATM-725). Its tree is the head commit's tree, so another task's commit made on the same branch in between was in the round and in every view after it.

**The rule** (`atm_review::rounds::as_increment`). A commit in the new range is **other work** when its message names another task of the project and none of the review's. atm-lib's `task_names` gives the names: each task's key and ID, archived tasks included. A commit naming no task is kept, since nothing tells it apart; without that, the existing round test's plain "the fix" commit would have been dropped. When there is other work, the round is a new kind, `commits`:
- its tree is the round before's tree with only the review's commits applied, oldest first;
- the round says what it left out (`left out 1 commit(s) of other work, made meanwhile: <sha> (feat(T-2): …)`).

After one such round, every later round of the review is built the same way, because a head's tree still has the other work in it. When an own commit doesn't apply without the other work (it changed the same lines), the range is kept whole, saying so. A review with no tasks behaves as before.

**The model.** `RoundKind::Commits { base, head, commits }` is a new variant, not a field on `Range`. Every exhaustive match then has to handle it, so nothing reads it as "head's tree" by mistake. `rounds::round_tree` rebuilds its tree from the rounds before it; `between` and `place` use it. `RoundKind::check` requires each listed commit to be a full ID (I32). The dashboard's `RoundKind` type has it; nothing in the page branches on a round's kind.

Worth a look:
- whether naming in the commit message is the right test (it's the one `atm vcs commit --record` already uses);
- that binary files changed by a kept commit aren't carried into a rebuilt round, since patches don't carry them (stated in the design doc).

Docs: `docs/code-review-design.md` (the rule), `docs/agent/reviews.md` (agents: commit with `atm vcs commit`), and the security doc (I32, plus an entry with a written review in place of a sandbox run).

Tests:
- atm-review: 8 cases, including interleaved commits, a chain of rebuilt rounds, a plain range when there's no other work, no tasks, naming by key or ID as a whole word, a commit naming no task, and a fix that needs the other work. The model's check and serialization are covered too.
- atm-vcs: `commits_between`.
- CLI: review of T-1, a commit of T-2, a fix of T-1, `atm review round`. Round 2 shows the fix only, its whole view T-1's changes, and T-2's file in neither.

Checked: `cargo test`, clippy, fmt, the whole CLI suite, `pnpm run check` and the unit tests.
