+++
id = "01a262a2-f152-7460-89e7-15a3183660be"
number = 304
title = "ATM-940: code reviews typed"
status = "approved"
tasks = ["ATM-940"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T01:06:15Z
updated = 2026-12-11T01:13:31Z
+++

ATM-940: no review ID, reference or status kept as text in atm-lib's API.

What to check:
- A task's `CodeReviewLink` keeps a `ReviewId` and a `ReviewRef`, read leniently. `CodeReviewStatuses` is keyed by `ReviewId`. Its status is a `CodeReviewStanding`: a review's `Status`, or `Unreadable`. It serializes as the names it had.
- A review's tasks are `TaskHandle`s: in the header, `NewReview`, `ReviewFilter`, the store's `set_tasks`, `TaskNames`, `key_now`, `names_task`, `review_keys::task_of` and the listener's `Work`.
  - review.md's tasks are parsed when it is read, with an older atm's `~` dropped.
  - A task that is neither a key nor an ID now makes the header unreadable (`files.rs`, with a new test).
- A person's text is parsed once at the edge with `reviews::task_handle` or `task_handles`. That covers the CLI's `--task`, `--add` and `--remove`, and the page's `ReviewOpening` and `ReviewTasks`. Those bodies stay text, so an old `~KEY` still reads.
- `task_reference` now gives an `Option`. A review list filtered by text that can't name a task lists no review. Before, the text was kept and matched nothing anyway (tests in `review_pages` and the `keys` integration test).
- What a watch tells is typed: `HeardComment` and `HeardDecision` carry a `ReviewRef`, a `ChainId`, `CommentId`s and a `TaskHandle`. So are the watch state's and the reminder's `ReviewRef`s, `awaited_reviews` and `waiting_review`.
- A draft has a `DraftId`: in `update_draft`, `remove_draft`, the REST route's segment and the app's commands. A draft reply's `reply_to` and `Place::Reply.to` are `CommentId`s.
- REST and `--json` output are unchanged.

Checks:
- clippy is clean.
- nextest: 2347 passed, 1 skipped.
- The CLI suite: 959 passed, 0 failed.
- pnpm check passed.

The handoff has a new "ATM-940" section. The diagram has a new `TypedReviews` node, and ATM-940 is gone from `TypedLeft`.
