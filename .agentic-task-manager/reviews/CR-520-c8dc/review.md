+++
id = "01a29611-a1a6-7024-948c-116a16fcc8dc"
number = 520
title = "The review store interface without its folder"
status = "approved"
tasks = ["ATM-1080"]
author = "claude:04883633"
worker = "claude:1e915263"
taken_from = "claude:04883633"
taken_at = 2026-12-22T06:42:20Z
reviewers = []
baseline = "d361497a6d636c6241513b0c70276744b7e9afe8"
created = 2026-12-21T00:47:47Z
updated = 2026-12-22T20:06:31Z
+++

A2d of atm on sidedb: the review store's interface without its folder. Callers outside atm-review no longer name a review's folder or files. No behavior change.

**What to check**
- **`ReviewStore::file_of` is replaced by `commit_adding(vcs, header)`.** It returns the commit that added the review. Before, review keys (ATM-630) took a path from the store and asked git itself. The folder store now finds the commit itself, and a store outside version control answers none.
- **`UnreadableFolder` (in `folder`) is now `UnreadableReview` (in `store`)**, its field `location`. It still serializes as `folder`, so the REST answer and `atm review list` print the same.
- **Reading a review from the shared branch's commit (ATM-1159) moved into atm-review** as `folder::as_committed`. The watch no longer builds `.agentic-task-manager/reviews/CR-…/review.md` paths. It has unit tests of its own in atm-review: changed files, unchanged files, a missing comments file, an unreadable header.
- **`atm_review::open::in_working_copy(copy)`** opens another working copy's reviews, read-only. It replaces the three places in atm-lib and atm-cli that did `FileStore::open(&copy.join(TASK_DIR))`. `FileStore` is no longer re-exported from atm-lib.

**Left as they are, on purpose**
- `ReviewStore::working_copy()`: it names the working copy, whose git review keys read, not a review's folder.
- `ReviewLocation` and `WorkingCopyFolder`: they say which worktree a review was found in.
- The watch's tests still write their fixture files at the folder's paths, as the folder store would.

**Checks:** cargo fmt, clippy, nextest (3,462 passed) and the CLI suite.
