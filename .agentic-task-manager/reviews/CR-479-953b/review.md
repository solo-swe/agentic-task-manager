+++
id = "01a2900c-2a4f-74b4-8520-89125179953b"
number = 479
title = "Reviews without --file"
status = "approved"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T20:44:06Z
updated = 2026-12-19T20:46:23Z
+++

Removing `--file`, as asked on CR-471 (c7). It landed after CR-471's approval, so it gets a review of its own.

## What changed
- **`atm review create` and `atm review round` no longer take `--file`.** A review is a commit range or the working copy. A document (a draft, a plan) is reviewed as the commit that adds it: `--range <before>..<its commit>`. Each later version is a commit too, named by its round. The CLI refuses `--file` (exit 2) and writes nothing.
- **The page's and the app's request** (`ChangeToReview`) drops `files`. A body naming files is refused as an unknown field (400). The dashboard never sent it.
- **Old reviews of files still read.** Their next round must be named. Without a name, atm says that files are no longer reviewed: commit the file and name the commit.
- **Removed as dead code:** atm-lib's `repository_of_files` (which submodule a set of files belongs to) and ATM-622's rule that kept the earlier round's files.
- **Skills and agent docs:** `atm-do-task`, `atm-loop-tasks` and `docs/agent/reviews.md` now say a draft is reviewed as its commit. In `docs/security-architecture.md`, I11 now says a new review's change is a range or the working copy.

## Tests
- Fixtures that opened reviews of files now use the working copy (the API's and the app's tests) or a commit range (the CLI suite, merge tests, scenarios). The sandbox's red-team review is now of a commit that changes the greeting.
- New tests: `--file` refused on `create` and `round`; a draft reviewed as its commit through two rounds; an old files review read, with its next round refused until named; `files` refused in a page's body.
- Results: Rust 3255 passed, the CLI suite all passed, the repository checks 987 passed, clippy clean.

## Left
The agent sandbox (`tests/sandbox/run.mjs`, which needs Docker and an API key) should run before the release PR, since a skill changed.
