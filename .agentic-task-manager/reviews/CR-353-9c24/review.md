+++
id = "01a26da3-8d13-7506-83e1-573ada289c24"
number = 353
title = "Comparisons resolve both sides, and vcs commit compares with the root resolved"
status = "approved"
tasks = ["ATM-998"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:22:44Z
updated = 2026-12-13T04:26:55Z
+++

CR-348 question 4, as decided again once the code was read: two rules for two purposes, and the bug behind mechanism R. (The task's name is from the first decision; its description has the new one.)

## What to check

- **The bug (`crates/atm-vcs/src/commit.rs`):** `atm vcs commit`'s file check (`paths`) and `--dir` check (`changes_under`) resolved the file's path but compared it with the root as given. A project opened through a link (macOS's `/var` is one) had its own files refused as "outside the repository". Both now compare with the root resolved, as `submodule_containing` already did.
- **The test (`commit/tests.rs`):** `a_project_opened_through_a_link_has_its_files_inside_it_whichever_way_they_are_named`: a real folder and a link to it, the root given either way and the file named from either spelling. Each is inside, and `..` from its `src` is the root itself. It failed before the fix ("a.rs is outside the repository") and passes now. On Windows it makes a directory symlink, which GitHub's runners allow.
- **The two rules written down:**
  - `real_path`'s doc (atm-vcs): only for comparing, always on both sides, on every platform; never stored or printed.
  - `pathtext::real`'s doc (atm-common): the rule for what atm keeps or shows (T-480); comparisons resolve both sides with `canonical`.

## Checks

- atm-vcs: 86 tests pass. atm-vcs and atm-common clippy clean, on Linux and for `x86_64-pc-windows-gnu`; `cargo fmt --check`.
- The `/repo` literals in atm-vcs's other unit tests still fail on Windows: ATM-994 moves them to the shared helper.
