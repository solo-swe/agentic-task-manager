+++
id = "01a29123-890b-7555-9f06-d20b11d3b01e"
number = 488
title = "Rewritten history: comments follow amends, rebases and squashes"
status = "approved"
tasks = ["ATM-1131"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T01:49:14Z
updated = 2026-12-20T02:47:27Z
+++

Rewritten history (ADR-018 §4.6, C10): review comments follow an amend, a rebase or a squash.

## What to check

**The Rewrite model** (`crates/atm-review/src/code_review/rewrite.rs`, commit e2a0350a)
- `rewrite_map` pairs old commits with new ones: the same patch, then a dropped commit to the newest new commit of the same task (a squash), otherwise none. Unchanged commits are left out.
- `LineMoves` (from `file_changes` with no context lines) says where a line went in the new commit, or that its file is gone.
- `Rewrite::apply_to_owners` moves `CommitOwners`; `Rewrite::moved` moves a chain's blame origin when its line survived.
- The case tables are in `rewrite/tests.rs`: rebase onto a moved base, reorder, amend, squash, drop, a file renamed or deleted, a line changed by the rewrite.

**Recorded once, beside the reviews** (commit 4f1df4ab)
- `ReviewStore::record_rewrite` and `rewrites`: `.agentic-task-manager/rewrites/<old head>-<new head>.json`, never overwritten, never through a symlink. A file that can't be read is left out. The store contract runs on the memory, folder, boxed and shared stores.
- `atm-lib`'s `record_rewrite` moves the chains only the first time; `commit_owners` applies every recorded rewrite.
- `atm review round` finds a rewrite when the last round's head isn't an ancestor of the new one, pairs from the review's baseline, and records it before the round. **The fork point is the review's baseline**, since `VersionControl` has no merge-base. The check runs only in the project's own repository: a round in a submodule is skipped.
- `atm vcs rewritten <amend|rebase>` reads git's `old new` lines on stdin (at most 1 MiB). Input that isn't two full IDs a line is refused whole.

**The hook** (this round)
- `atm-db`'s `jsongit/hooks.rs`: git's `post-rewrite` in the folder git runs hooks from. A hook already there is kept as `post-rewrite.before-atm` and runs first with the same input. With one kept already, both are left alone. An older atm's hook is rewritten. In a committed hooks folder it runs the `atm` on the PATH and is never staged.
- `atm db init` installs it (its `--dry-run` says so); `atm vcs hooks install rewrite` installs it again; `atm doctor` warns while it isn't atm's current one.
- `docs/security-architecture.md` gains I41.

## Tests
- Unit: atm-review's rewrite tables and store contract, atm-lib's `rewritten` and `origins`, atm-db's `jsongit/hooks`, atm-cli's `db` and `vcs`.
- CLI suite: `tests/scripts/reviews/rewrites.test.mjs` (init, an amend recorded by the real hook, a hook kept, doctor and reinstall, refused input), and `dry-run.test.mjs` updated.

**Before the release PR:** the hook changes what every clone runs after a rebase, so run the agent sandbox.
