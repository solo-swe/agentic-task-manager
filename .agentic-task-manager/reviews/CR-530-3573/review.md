+++
id = "01a29fe9-cc9d-709b-8dec-d4343e1e3573"
number = 530
title = "The archive commands on sidedb say it needs none"
status = "approved"
tasks = ["ATM-1083"]
author = "claude:1e915263"
reviewers = []
baseline = "29fb3067de2f640d21116b6e39241b27fb685c45"
created = 2026-12-22T22:40:29Z
updated = 2026-12-22T23:29:30Z
+++

A project on sidedb needs no archive (ADR-017 §2), and now says so.

- The store says whether it keeps an archive: `Store::archive_support`, `Kept` by default, `NotNeeded(why)` on sidedb (beside `task_branches`, the same shape). The memory store plays either (`with_archive_support`), and its shared opens pass it on.
- `atm db archive` (dry run too) and `atm db unarchive` refuse up front on such a project, with sidedb's reason: finished tasks stay where they are, and its lists come from sidedb's index.
- The archive hint is never given there: not after done (and no hint recorded for the day), not in `atm project status`'s `suggest`, not in the task snapshot the dashboard reads.

What to check:
- `crates/atm-lib/src/archive.rs` `keeps_an_archive`, and its three callers in changes.rs, status.rs and snapshot.rs.
- The CLI test in `tests/scripts/sidedb-store.test.mjs`: the three commands exit 1 with the reason, status has no suggestion, and no archive file appears.
