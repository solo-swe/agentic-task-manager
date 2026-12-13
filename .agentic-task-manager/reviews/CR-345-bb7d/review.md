+++
id = "01a26be3-7c39-72fd-8099-f305570dbb7d"
number = 345
title = "Unit tests start no git, and the start lock is a runtime part"
status = "approved"
tasks = ["ATM-987"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T20:13:20Z
updated = 2026-12-13T02:13:59Z
+++

The macOS service test that found the server's start lock held by no one: the cause, and both fixes.

## Cause
Unit tests started the machine's git. About ten call sites in atm-lib, plus atm-vcs (`GitVcs::new`) and atm-review (the review counter's `--git-common-dir`), called `Git::system()` instead of the runtime's git. Under `cargo test`, test threads share one process. A git child forked from one thread kept the start lock's file (an flock, held per open file description) open until it ran exec. The fake clock let the lock's wait take no real time, so another test found the lock held. Fork is slowest on macOS, which is why it showed there.

## Fix A: one git, the runtime's
- Every layer runs the git it is given: `atm_vcs::open(config, git)`, `Vcs::git(root, git)`, `atm_review::open::open(config, clock, git)`, `FileStore::with_git` (a store opened only to read has none, and refuses to number a review), `StoreMaintenance::of(folder, runtime)`, and `merge_versions(…, here, runtime)`. `GitVcs::new` is gone.
- `dashboard/tests/checks/machine-git.test.ts`: outside integration tests, only `crates/atm-lib/src/runtime.rs` names `Git::system(`.
- Integration tests that go through a real repository say so explicitly (`with_git(Git::system())`).
- Unit tests now get a scripted git (`test_support::outside_git`, `file_store`). Twenty atm-review folder tests used to start git without anyone noticing.

## Fix B: the start lock is a part of the runtime
- `ServerRecordStore::try_start_lock`: in files, the OS lock on `server.lock`; in memory, a flag. The service tests use the memory one, so they hold no file at all.
- `crates/atm-db/tests/server_lock.rs`: two file stores on one folder take turns, and the lock is released on drop.

## Check
- That no unit test starts a process: unit tests pass on scripted git, and the check holds.
- `take_start_lock`'s wait and refusal (`service.rs`).
- That `atm db merge-driver` still asks git in the folder git runs it in.

Checks run: unit tests (2631) and coverage at 100% in every crate, Rust integration tests (196), the CLI suite, workspace clippy, Windows-target clippy for atm-db, atm-review and atm-vcs, fmt, and the repository checks.
