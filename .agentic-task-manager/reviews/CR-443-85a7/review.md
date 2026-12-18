+++
id = "01a2880a-7822-73b0-b6d1-da1a760f85a7"
number = 443
title = "Review rounds: scenario tests, 9 problems found"
status = "approved"
tasks = ["ATM-979"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T07:25:17Z
updated = 2026-12-18T20:45:15Z
+++

Scenario tests for review rounds (`crates/atm-review/src/rounds/tests/scenarios.rs`). Each test adds a task's rounds one after the other through `as_increment`, the way `atm review round` does, on atm-vcs's `FakeRepository`, then reads them back the way a reviewer does: each round's files, the view from the base, the view since the round before, and comments placed. 17 scenarios: 7 pass and 10 find a problem, each ignored with the problem as its reason.

## What works
- Range rounds that add, change, delete, change back, or bring nothing new.
- Files rounds of a document through its edits.
- Other work between rounds (left out, as ATM-786 meant).
- A range that starts before the last round's end.
- Binary files by range, and in rounds of own commits (ATM-1027).
- A comment followed past lines added above it.

## The problems found (failing test → likely cause → severity)
1. **A files round drops its binary files** (`a_files_round_of_an_image_shows_it`, `an_image_beside_text_in_a_files_round_shows_both`). `tree()` rebuilds a files round from the empty tree plus its patch, and the patch doesn't carry binary files. An image reviewed with `--file` isn't in the round at all, and a report's screenshots are missing. **Major** (ATM-IN-44).
2. **A working round drops its binary files** (`a_working_round_keeps_its_binary_files`). Same cause, `tree_after(base, patch, binary)`: a live review's checkpoint loses an image it changed. **Major**.
3. **A range after a files round shows its files whole, as added** (`a_range_then_a_files_round_then_a_range_show_what_each_changed`). `between()` starts the view from the files round's tree, which holds only the files that round names; every file the range changes is "added". **Major**.
4. **Other work in a range after a files round is kept** (`other_work_in_a_range_after_a_files_round_is_left_out`). `as_increment` returns a range after a files round unchanged, so another task's commits show (with problem 3, as whole files). **Major** (ATM-IN-43).
5. **Other work inside a first round is kept** (`other_work_inside_the_first_round_is_left_out`). `as_increment` filters only from the round before's head, so round 1 shows every commit in its range. **Medium**.
6. **A merge from the base counts as the review's own work** (`a_merge_from_the_base_is_not_the_reviews_work`). The merge commit names no task, so it is applied, and its diff against the first parent brings in everything the base gained. **Major**.
7. **A rebase shows the base's work** (`a_rebase_keeps_the_round_to_the_reviews_own_change`). The rebased copy of round 1's commit doesn't apply on round 1's files, so `as_increment` keeps the range whole, base commits included. **Major**.
8. **An old-side comment is placed on new text** (`an_old_side_comment_isnt_placed_on_new_text`). `place()` ignores `Anchor.side` and follows the lines in the round's tree, so a comment on a removed line lands on the line that replaced it, with no sign that it moved. **Major** (silently wrong).
9. **A comment on a file that a later files round doesn't name drifts** (`a_comment_on_a_file_a_later_files_round_doesnt_name_stays_where_it_was`). The files round's tree lacks the file, so `place()` finds no text and reports it drifted to (0, 0), though nothing changed. **Medium**.

## Not covered here
- **Renames:** the fake detects none (git does). The rename cases stay with the integration tests.
- **A submodule moved:** the fake's commits hold no gitlinks.

## Proposed fixes (in the outcome, for Hakan to decide)
- A. Rounds keep their binary files (problems 1 and 2): files and working rounds take binary files from the working copy or the base when they are made, as ATM-1027 did for own commits.
- B. The view after a files round (problems 3 and 9): views and `place` compare a files round's files only, and carry the other files from the round before.
- C. Own work only, in every round (problems 4 to 7): filter the first round and a range after a files round too; treat a merge commit as other work, its own changes aside; recognize rebased copies of earlier rounds' commits by their patch.
- D. Old-side anchors (problem 8): place an old-side comment on the old text of the view, or show it drifted.
