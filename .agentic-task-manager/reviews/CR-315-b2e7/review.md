+++
id = "01a263e2-c96e-7716-b627-499cf7d6b2e7"
number = 315
title = "Unit coverage: the CLI's review commands on a fake repository"
status = "approved"
tasks = ["ATM-952"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T06:55:36Z
updated = 2026-12-11T06:56:27Z
+++

Step 7 of the plan to 100% unit coverage: the CLI's review commands unit-tested on a `FakeRepository`.

What to check:

- **The seam.** atm-review's `list_everywhere` no longer runs `git worktree list`: it takes the copies
  (`WorkingCopyFolder`: folder and branch). atm-lib's `list_naming(project, filter)` builds them from the project's
  folder (its branch first) and the task store's `working_copies()`, once each; a project with no folder lists its
  review store's reviews, on no branch (`ReviewLocation::working_copy` is an `Option` now).
- **Behavior.** `review list` no longer refuses a project without a folder; the review page's list and its branch go
  through `list_naming` alone. A files round keeps a previous file only if version control still has it
  (`file_stamp`), not by looking in the process's folder.
- **Tests.** `review/open/tests.rs` and `review/read/tests.rs` (on `review_folder_in_repository`), atm-lib's
  `reviews/tests/listing.rs`, atm-review's tests and integration tests giving the copies.
- **Floors.** atm-cli 83.39 to 87.41, atm-lib 98.77 to 98.96; atm-review stays at 100.
- The handoff's ATM-952 section and the diagram.
