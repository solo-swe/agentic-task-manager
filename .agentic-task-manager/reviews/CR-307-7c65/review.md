+++
id = "01a26305-656c-70ee-9048-738f1fb27c65"
number = 307
title = "No serde_json Value where atm knows the shape"
status = "approved"
tasks = ["ATM-944"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T02:53:47Z
updated = 2026-12-11T02:56:41Z
+++

ATM-944: JSON atm knows the shape of is a type of its own, not `serde_json::Value`.

What to check:
- **REST (atm-api):** `RequestBody` (validated once, read as `request::<T>()` or `object_request::<T>()`), each route's answer struct, `Stamped<T>`, ETags made of tuples. The REST tests pin the same JSON as before. A refused body's message may now end with "at line N column M".
- **CLI `--json`:** each command's answer struct beside the command (the review commands' in `review.rs`, `as_json!` gone), `to_json_line` for the watch and the hook, `ServiceReport<T>`, `ServiceStatus` flattening the server record, `TaskSnapshot::listed()`. The CLI suite (959 pass) pins the output.
- **Hook input:** `agent_hooks::HookInput`, shared by `review inbox --hook` and `claim heartbeat --auto`.
- **Small records:** `ServerRecord::parse`, `ServerIdentity` through a lenient `WhoamiAnswer`, `LockOwner` (a wrong-typed field shows as "unknown"), `ReviewCounter`, `atm_common::lenient` now public, `read_json<T>` generic.
- **Kept, by your decision:** `Value` in the records, the merge drivers, the migrations and the app's commands. ATM-945 (backlog) reconsiders it.

Checks: clippy clean, nextest 2353 pass, CLI suite 959 pass, pnpm check pass.
