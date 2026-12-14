+++
id = "01a2719a-6e0a-77db-ada5-bf2361efb199"
number = 374
title = "Rounds of a review’s own commits carry their binary files"
status = "approved"
tasks = ["ATM-1027"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T22:51:15Z
updated = 2026-12-13T22:56:37Z
+++

A later round made of the review's own commits (ATM-786) is rebuilt from the round before plus the commits' text diffs, and binary files never travel in a text diff. So the round's tree lacked them, its file list didn't name them, and a report's screenshots added in such a round came back 404.

## What changed
- **atm-vcs:** `tree_with(tree, commit, paths)` returns `tree` with `paths` as `commit` has them (taken from it, or removed where it has none). It runs in a temporary index, the same way `tree_after` does. The fake repository and the `VersionControl` handle have it too.
- **atm-review `rounds.rs`:**
  - Recording a round of own commits (`own_commits_applied`): after each commit's patch is applied, its binary files come from that commit. The round's diff, and so its file list, now names them.
  - Rebuilding such a round's tree (`round_tree`): the binary files each of the round's commits changed are read from the commits themselves, not from the round's list. Rounds an older atm recorded therefore show their images too, and nothing has to be re-recorded.
- **atm-cli:** a dry-run test for `atm db init`, covering three lines from ATM-971 that the coverage gate flagged on this branch.

## What to check
- `round_tree` costs one extra `git diff` per own commit in the round.
- A binary file an own commit changed takes its content from that commit. Other work's later changes to the same file stay out, as they do for text files.

## Tested
- Unit tests on the fake repository: a round with its binary files listed and one without, both getting them, and a commit that's gone, refused. Scripted git for `tree_with`: taken, removed, no paths, and each step refused.
- Integration tests in throwaway repositories: a range's binary files changed, added and deleted all match the head's tree. A round of own commits after another task's commit lists and serves its PNGs and leaves out the other task's. A round recorded without them still has them.
- With this branch's atm on a private state folder, the dashboard renders all images in the reports of CR-365 (3), CR-366 (2) and CR-370 (13). They were broken before, and the PNGs are listed in the Diffs now.
- Workspace: 2850 tests pass. Clippy and `cargo make coverage-rust` pass.

## Not covered
CR-368's broken image is a different case. That review is of the report file whole (`--file`), so its rounds hold only report.md, and the screenshot was never part of the review.
