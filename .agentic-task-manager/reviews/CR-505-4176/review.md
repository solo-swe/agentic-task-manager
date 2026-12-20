+++
id = "01a292a6-9049-73b8-b771-e3382c244176"
number = 505
title = "A review answers to its tasks worker"
status = "approved"
tasks = ["ATM-1155"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:51:59Z
updated = 2026-12-20T08:59:06Z
+++

Build step 1 of [the review ownership design](docs/review-ownership-design.md) (§2.1): a review answers to its task's **worker**, so it outlives the session that opened it.

**The model**
- `ReviewHeader.worker` sits beside `author`. `review.md` writes it after the author and leaves it out when it is none, so an older atm reads the file as before. The memory store and the folder store both keep it (`set_worker`, covered by the store contract). The review merge driver takes it from the side that changed, so a take on another clone survives a merge.
- `ReviewHeader::answerer()` is the worker, else the author.

**The rules** (`atm-review/src/rules/table.rs`)
- Rounds, asking for review and the summary are now the answerer's; closing, the tasks and the baseline are the answerer's or a reviewer's. When a worker is set, a refusal names it: "only CR-7's worker adds its rounds". With no worker, the author's wording is unchanged.
- With no reviewers named, `decides` excludes the worker as well as the author.

**Taking a task takes its open reviews** (`reviews::take_reviews`)
- When an agent starts a task (`atm task state … in_progress`, `atm loop next --claim`), it becomes the worker of that task's open reviews.
- These are left alone: reviews it already answers, ended or live reviews, and any start by a person. A person becomes a worker only through `adopt` (ATM-1156).

**The watch and the reminder**
- A review with a worker belongs to that worker alone. It counts for the worker even on a task the worker never started, and no longer for the earlier session.
- With no worker, nothing changes: the author, or the tasks one started (ATM-600).

**Other**
- `TaskDecision::InReview` now holds a `Box<ReviewHeader>`, because clippy flagged the larger enum once the header grew.

**Tests**
- Rules: the worker answers and the old author is refused; neither decides.
- The store contract, `review.md` round-trips, the merge.
- `take_reviews`: a second agent's start takes the review, a person's start takes none, an ended review is never taken.
- The watch's ownership and open-review rules.
- Two CLI scenarios (`review-worker.json`): the next agent's round goes in, and the first session's is refused.
- Checks: nextest 3428 passed, the full CLI suite passed (fail 0), clippy and fmt clean.
