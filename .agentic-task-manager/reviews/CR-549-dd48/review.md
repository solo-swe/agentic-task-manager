+++
format = 2
id = "01a2af23-86b2-7765-b802-3006ad70dd48"
number = 549
title = "The service reuses opened sidedb handles"
status = "approved"
covers = ["ATM-1327"]
author = "claude:1e915263"
reviewers = []
baseline = "623ce17c30038acc9e5640d4d7001bfe6dd68db0"
created = 2026-12-25T21:37:50Z
updated = 2026-12-25T21:42:19Z
+++

The service reuses opened database handles (your call: 8 ms is a fast open, so reuse the handle instead of asking sidedb for a faster one).

## What was wrong

The dashboard service opens a project for every request (`workspaces/member.rs`, `Member::project`). That builds a new store, which opened the sidedb database again: about 8.5 ms each time, on top of the request's own work.

## The change, all inside the sidedb store's module

- **Idle handles:** a process-wide list of the handles this process opened that no store holds now, keyed by clone root, database and author.
  - A store takes an idle one instead of opening its database.
  - Its handle goes back to the list when the store goes (`LentDatabase`'s `Drop`).
  - A store with no clone (the in-memory ones in tests) opens its own as before.
- **Why lend rather than share:** sidedb 0.7's handle is `Send`, `!Sync` and not `Clone`, and its author is set per handle (`with_author` takes it by value), per its docs on docs.rs. So a handle serves one store at a time.
  - Two requests at once each have their own handle, and there are only ever as many as stores at once.
  - A handle writing as one person is never lent to a store writing as another, because the author is in the key.
- **Reads stay fresh:** the store and its snapshot are still made per request, and only the handle lives on. sidedb's docs say another process's writes are seen at once, so a handle kept from an earlier request reads what the CLI wrote since.
- Nothing above the store's module knows any of this. A CLI command still opens once, as before.

## Measured

`bench.mjs --page --sizes 10000`, a release atm, through `atm _serve`:

| | before | after |
|---|---|---|
| sidedb: the board's page, repeated | 0.07 s | 0.04 s |
| sidedb: the project's load | 0.04 s | 0.01 s |
| files: the board's page, repeated | 0.28 s | 0.28 s |

## Tests

- A store's handle goes back when the store goes, and the next store of its clone takes it. That store has an empty repository of its own, so it can only read the data through the lent handle.
- While one store holds the handle, another opens its own.
- A store writing as another author is not lent the handle.
- Workspace: 4,025 tests pass. Clippy and the CLI suite are clean.
