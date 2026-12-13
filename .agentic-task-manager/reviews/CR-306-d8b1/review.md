+++
id = "01a262bd-d9d2-71ad-ac5a-494c6968d8b1"
number = 306
title = "ATM-942: version control's revisions and paths typed"
status = "approved"
tasks = ["ATM-942"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T01:35:38Z
updated = 2026-12-11T02:56:18Z
+++

Version control's revisions and paths typed (ATM-942); the handoff's "ATM-942" section says it all.

What to check:
- **Object IDs** (`atm-vcs`): every ID git answers is an `ObjectId`, parsed where the answer is read (`GitVcs::ask_object`, `history.rs`, `diff.rs`, `files.rs`, `commit.rs`). An answer that is no full ID reads as none; a commit between two revisions that isn't one is an error (tests in `history/tests.rs`, `files/tests.rs`, `diff/tests/scripted.rs`).
- `Rev::of(&ObjectId)` and `CommitSha::of(&ObjectId)` replace the `Rev::new(&text)` round trips at the callers; `ObjectId: Borrow<str>` lets FakeRepository's maps, keyed by IDs, be looked up by a revision's text.
- **Paths**: `ProjectPath` (atm-common) is reused for a path in the repository rather than a second type; its doc and message now say "a path in the project". `paths` and `changes_under` give them (the user's names stay text, checked there); `commit`, `diff_files`, `any_not_ignored` and the file questions take them; a listed file that isn't one is left out.
- Callers: a task's commit (`code/commit.rs`, `TaskCommit.files`), a files round (`rounds::from_files`, `repository_of_files`, the CLI's `review round` keeping the last round's files), a live review's files, atm-docs' `ViewableFile.file` (parsed once in `checked`).
- Kept as text on purpose: `FilePatch.submodule` (read from a patch) and a review round's recorded shas (the round file's text).
- REST, `--json` and files unchanged (each type serializes as its text); the CLI suite passes (959).
