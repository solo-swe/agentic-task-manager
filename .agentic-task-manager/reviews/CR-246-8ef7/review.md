+++
id = "01a235cf-392b-7253-ae09-f586d14f8ef7"
number = 246
title = "atm task deps names another project’s task by its key and status"
status = "approved"
tasks = ["ATM-861"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T08:11:42Z
updated = 2026-12-02T16:12:39Z
+++

`atm task deps` named another project's dependency `<project id>:<UUID> (missing)` though it was there.

## The fix
`task_dependencies` (`crates/atm-lib/src/query.rs`) now asks `foreign::Lookup`, as the task views do, for a `<project id>:<UUID>` dependency: `id` its key there (`COR-5`), `status` as that project has it (`…, archived` when archived), its `name`, and `reference`, the reference as written. `missing` only when its project isn't registered, is gone, or hasn't the task. `waited_on_by` is unchanged (this project's tasks).

## Tests
- atm-lib (`foreign/tests.rs`): in progress, done, archived there; a task the project hasn't; unregistered; registered but its folder gone.
- CLI (`keys.test.mjs`): `atm task deps` and `--json` across two registered projects, before and after the other's task is done, and once it's gone.
- clippy, fmt, atm-lib and atm-cli tests, the whole CLI suite: all pass.

## To check
`atm task deps ATM-857` here now shows `COR-5 (todo), COR-6 (todo)`.
