+++
id = "01a26079-bb18-7686-9df2-eea920bc0acf"
number = 285
title = "One TestDir"
status = "approved"
tasks = ["ATM-922"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T15:02:00Z
updated = 2026-12-10T17:14:33Z
+++

One TestDir (ATM-922).

What to check:
- `crates/atm-common/src/test_dir.rs`: the one `TestDir`, behind atm-common's `test-dir` feature (Cargo.toml), turned on in each crate's dev-dependencies only, never in a build atm ships. A folder of the test's own: named by process and count, emptied first if left over, canonical (no Windows `\\?\`), removed on drop; `with_file(path, content)` gives the file's path. Its own test.
- The six copies removed (atm-fs, atm-db, atm-review, atm-lib, atm-api `src/test_dir.rs`, and the CLI's in `commands/test_project.rs`); every use now names `atm_common::test_dir::TestDir` (no alias).
- The CLI: `folder_in(&dir, list)` and `review_folder_in(&dir, list)` replace the methods its copy had; the builder chains are plain `with_file` calls.
- Unit tests that made folders by hand now use it: option files, a review's text, the watch cursor and lease, a decision's folders, a commit's paths, other projects' scene (each left folders behind before, or removed them by hand).
- Left (in the handoff): a few integration tests still make their own folders.

Checks: clippy clean, 1899 unit tests, 199 integration tests, repository checks 838.
