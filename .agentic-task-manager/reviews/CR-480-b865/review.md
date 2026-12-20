+++
id = "01a29024-4eb4-7065-9bda-1ee09248b865"
number = 480
title = "The Store answers its stored size"
status = "approved"
tasks = ["ATM-1077"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T21:10:28Z
updated = 2026-12-19T21:52:42Z
+++

ATM-1077, narrowed with you today: the Store's `sizes()` becomes a question any store can answer. `raw` stays as it is, as you decided.

## What changed
- **`Store::sizes() -> (u64, u64)`, named after `tasks.json` and its archive, becomes `Store::stored_size() -> StoredSize { working, archive }`.** It is how much room the task data takes where the store keeps it. Each store measures its own storage: the JSON store its two files, the memory store none.
- **`ByteCount`** (atm-common, `archive`): a newtype for the bytes. It serializes as a plain number, so no JSON changes. `kilobytes()` replaces the `/ 1024` in the reports. `format_size`, `archive_hint`, `ChangeData::size`, the snapshot's `bytes` and the status report's `file_bytes` and `archive_bytes` all take it.
- **No behavior change:** the same numbers in `atm project status`, `atm db archive`, the archive hint and the REST API's snapshot.

## Why `raw` stays
`problems()` only holds what a tolerant read found, in that read's own wording. `atm doctor` checks the stored document itself, so routing it through `problems()` would change doctor's output. `raw`'s default on the trait (built from `record()` and the archived tasks) already suits any store; only the JSON store overrides it. `stamp`, `subscribe` and the coordination and working-copy methods wait for A3, A9 and ATM-1079, as agreed.

## Tests
- New: the JSON store's stored size (its two files, no archive, an archive that is a folder). `ByteCount`'s `kilobytes()` and `format_size` at the MB edge.
- Results: Rust 3255 passed, the CLI suite all passed, clippy and ast-grep clean.
