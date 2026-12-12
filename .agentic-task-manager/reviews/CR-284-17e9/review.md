+++
id = "01a25f5b-8689-744a-8866-e4df9eb817e9"
number = 284
title = "One FakeRepository"
status = "approved"
tasks = ["ATM-921"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T09:49:23Z
updated = 2026-12-10T17:12:45Z
+++

One FakeRepository (ATM-921).

What to check:
- atm-vcs `fake.rs`: the repository's data (working copy, commits with files/message/parent, names, trees, submodules, shown folder, remote, refusing hook); `commit_on_head` and `commit`; `made_commits`, shared by every handle with the trees made.
- `fake/version_control.rs`: a hand-written `VersionControl` (no mockall closures): revisions resolved by HEAD, name, ID, unique start, `<rev>^`; history from parents; diffs of ranges, the working copy, files and trees worked out from files; `tree_after` applies a patch and refuses one that doesn't fit; `commit` moves HEAD; `paths` refuses what git would. `submodule_containing` answers None (no folders on disk).
- `fake/patch.rs`: a -U0 line diff (LCS), binary files listed not patched, the no-last-newline marker; `apply` checks each hunk's lines.
- Tests: `fake/tests.rs`, `fake/patch/tests.rs`; atm-review `rounds/tests/repository.rs` rewritten to check what rounds hold instead of the calls made; atm-lib code tests (commit, commit_record, repository) on it; the two copies removed.
- atm-docs' and atm-api's tests on the fake pass unchanged.

Checks: clippy clean, 1898 unit tests, 199 integration tests.
