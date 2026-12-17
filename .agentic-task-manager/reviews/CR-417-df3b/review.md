+++
id = "01a27826-fa6b-70ab-acc8-e28cc884df3b"
number = 417
title = "Branches keep their own build cache (ADR-016 §1)"
status = "approved"
tasks = ["ATM-1003"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T05:22:30Z
updated = 2026-12-15T05:43:43Z
+++

ADR-016 §1 in CI: a push to any of this repository's branches saves the Rust build job's cache, which GitHub restores only for that branch (and pull requests into it). Clippy's and cargo-deny's caches are still saved from main only, and no pull request's run or dispatch saves one.

To check:
- `.github/workflows/ci.yml`: `rust-build`'s `save-if` is `github.event_name == 'push'`. Clippy and cargo-deny keep `github.ref == 'refs/heads/main'`.
- `dashboard/tests/checks/ci-workflow.test.ts` checks each cache's `save-if` by its job. With clippy's planted as `push`, it failed, naming clippy.
- `docs/security-architecture.md`: I19's new rule, and an entry explaining why a branch's cache can't poison another run.
- `AGENTS.md`'s cache paragraph.

Measured on this branch:

| Rust build | cold, 49462380570 (main has no cache under the new job names) | warm, 49467454342 (the branch's own cache) |
|---|---|---|
| Windows | 22m 42s (tests compile 15m 57s, atm 4m 04s) | 5m 47s (2m 54s, 46s) |
| macOS | 13m 05s | 4m 38s |
| Linux | 11m 19s | 3m 19s |

The warm run's wall time was 8m 00s. The branch's three caches are 2.6 GB (`gh cache list --ref refs/heads/fast-releases`), and `main`'s are still there.

**Not met exactly: "only the changed crate compiles".** With no Rust changed, the warm Windows build still compiled for 2m 54s. That's the workspace's own crates: rust-cache keeps only the dependencies by default (`cache-workspace-crates: false`), and cargo would rebuild our crates after a fresh checkout anyway, since it judges freshness by file modification times. Getting to "only what changed" would need both `cache-workspace-crates: true` and restoring the files' times from git before building. The cache would grow by our crates' artifacts, against the 10 GB. Your call: accept as is, every build is under 10 minutes, or do that as a follow-up.

**The cache limit:** the repository holds about 9 GB now. Most of it is under the old job name (`rust`), which nothing reads any more and which expires after 7 days unused. Once main saves under the new names, main plus one active branch will be about 10 GB. Past that, GitHub evicts the least recently read, likely main's build caches, which costs a new branch one cold first run.

The macOS CLI suite in the warm run never got a runner (GitHub's macOS capacity notice) and was rerun. No test failed.
