+++
id = "01a262b0-2feb-763e-843e-1709589d7158"
number = 305
title = "ATM-941: the coordination record and branch names typed"
status = "approved"
tasks = ["ATM-941"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T01:20:43Z
updated = 2026-12-11T02:55:47Z
+++

ATM-941: the coordination record and branch names typed.

What to check:
- `BranchName` (atm-common `ids.rs`) is git's rule for a branch, not `valid_branch`: the task named `valid_branch`, but it is narrower than git's, and a branch a working copy has checked out must not be lost. `valid_branch` stays the rule for `meta.workflow.base` (doctor, `atm project workflow set`) and for `file_on_remote_branch`. The handoff's ATM-941 section says why.
- `WorktreePath`: a working copy's folder as atm writes it (`PathText::shown`), compared as written; empty or multi-line text is none.
- Each coordination entry's task, agent, branch and worktree are typed and read leniently: text that is no ID, branch or folder reads as absent, is written back, and is named by doctor (new test in `coordination/entry/tests.rs`).
- `CoordinationRecord` is keyed by `&TaskId`; its section keys stay text inside so a malformed key is still kept and named.
- Branches are typed where they come from: `head_branch`/`checked_out_branch` (a HEAD naming no branch is none), `WorkLocation`, `WorkingCopy`, `Store::branch`, `default_base` (`BranchName::main()`), `Workflow::base`.
- atm-lib's change and loop code take the project's `Actor` instead of its name.
- `atm project workflow set --base` parses at the CLI's edge, refusing with doctor's message and exit code (`project_info::base_refusal`), so the security scenarios keep their output.
- Files, REST and `--json` output unchanged.

Checks: clippy clean, nextest all pass, CLI suite, pnpm check.
