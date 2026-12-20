+++
id = "01a29046-b72b-76b4-8d1c-75f662940ef5"
number = 481
title = "The review store answers what waits on someone"
status = "approved"
tasks = ["ATM-1147"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T21:48:03Z
updated = 2026-12-19T21:53:44Z
+++

ATM-1147, finished as you decided: no change feed (that's for sidedb's review store), and `waiting_on(actor)` as the one query, with `reviews()` kept for the readers that need every review whole. The version per review, and writes answering with what they changed, came in ca84a30 earlier.

## What changed
- **`ReviewStore::waiting_on(&Actor) -> Vec<WaitingReview>`:** the reviews waiting on someone, longest waiting first. Its default reads every review, so the folder and memory stores answer it as before. A store with an index (sidedb's) overrides it.
- **The rule moves into atm-review** (`atm_review::waiting`): `needs`, `waiting_for` and `waiting_on`, beside the review model. atm-lib's summary asks the store and no longer filters every review itself.
- **Typed (the Rust guide):** why a review waits is `WaitReason { Review, Answered }`, no longer a `&'static str`. It is still served as `"review"` and `"answered"`, so the list's `waiting` and the summary's `why` read the same.

## Tests
- The ATM-606 tables moved with the rule (every status, author and reviewer case, and the answered cases).
- New: `waiting_on`'s order and filter (none, mixed, not yours), and how a reason is served.
- Rust 3260 passed, the CLI suite 1053 passed, clippy and ast-grep clean.
