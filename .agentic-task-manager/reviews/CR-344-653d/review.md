+++
id = "01a26bbd-97c4-7075-ad88-6c35c487653d"
number = 344
title = "Windows: two tests built paths that are not absolute there"
status = "approved"
tasks = ["ATM-988"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T19:31:56Z
updated = 2026-12-13T01:55:03Z
+++

## What changed

CI's Windows job failed in atm-db: `jsongit::paths::tests::the_main_worktree_is_the_folder_of_the_clones_git_folder`
expected `/work/main` and got `D:\work\main`. On Windows, a path that starts with `/` has no drive, so it isn't
absolute, and atm puts the current drive in front.

- `crates/atm-db/src/jsongit/paths/tests.rs`: the root is `std::env::temp_dir()`-based, absolute on every platform.
  The bare clone's common folder is built the same way.
- `crates/atm-review/src/folder/tests/places.rs`: the same problem, found by the sweep below. Joining
  `/work/main/.git` onto a `D:\…` root keeps the drive, and the expected path had none. It now uses a temp_dir-based
  common folder.

**The sweep.** I checked every test in atm-db, atm-docs, atm-fs, atm-lib, atm-review and atm-vcs that builds a Unix
absolute path; CI hasn't run those crates on Windows yet, since `cargo test` stops at the first crate that fails. The
rest are lexical: they compare part by part (`Path` equality, `components()`, strings joined with `/`) and never
make a path absolute. `Path` equality accepts either separator on Windows. CI's next Windows run is the real check.

## Please check
- Whether any lexical test I passed over could still build a printed string with `\` on Windows.

## Checks run
- Both tests pass on Linux. Windows-target clippy (`x86_64-pc-windows-gnu`) passes for atm-common, atm-db and
  atm-review.
