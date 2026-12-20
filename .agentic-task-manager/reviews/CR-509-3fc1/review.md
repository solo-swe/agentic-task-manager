+++
id = "01a292df-def6-7222-9d36-134dfe223fc1"
number = 509
title = "Review decisions across clones on the shared branch"
status = "approved"
tasks = ["ATM-1159"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T09:54:34Z
updated = 2026-12-20T10:00:16Z
+++

Step 5 of the review ownership design (§2.5, Q3 as proposed): a decision made on one clone of a shared branch reaches the agent on another.

What to check:
- **The fetch** (atm-vcs `fetch_branch`): `git fetch --quiet --no-tags origin +refs/heads/<branch>:refs/remotes/origin/<branch>`, the branch checked out only, with `GIT_TERMINAL_PROMPT=0`. Nothing is merged and no working file changes.
- **The watch** (`review_listen/upstream.rs`): in a shared project (`meta.workflow.shared`, in git, on a branch), a running watch starts a fetch at once and then every five minutes, in a background thread. A fetch's end wakes the watch, and a failed fetch is only tried again at the next. Each time the fetched tip moves, it reads the open reviews' `review.md` and `comments.md` as that commit has them (only those whose files changed since the merge base) and judges them as its own look does (`judge`, split out of `look`).
- **The mark:** comments and decisions found there carry `"upstream": true` (in words, `(upstream: pull first)`). Nothing is added to events heard here. A decision is told once per watch, since this clone's own look sets the review's status back until it is pulled. A takeover isn't told from upstream.
- **The dashboard:** the review page gains `delivery` (`here` / `next_push`). On a shared branch the decision form says "Pushed with your next pull and push".
- **The loop skill and `atm docs shared`:** on a shared branch, commit `.agentic-task-manager/reviews` with `tasks.json`, and pull before acting on an upstream line.
- **Known gap:** an approval's words are passed over, as they are here (Approved counts as ended). If the agent restarts its watch without pulling, the next tip can tell a decision again.
- **Tests:** atm-vcs `remote/tests.rs`, `review_listen/tests/upstream.rs`, the page tests, `ReviewHeader.component.test.ts`, and the CLI suite's `reviews/upstream.test.mjs` (two clones and a bare origin: Bob's request for changes reaches Ana's watch before she pulls).
