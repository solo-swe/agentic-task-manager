+++
id = "01a25f50-03ad-7405-bf2b-731ed18ea04e"
number = 282
title = "Other projects through the runtime"
status = "approved"
tasks = ["ATM-919"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T09:36:49Z
updated = 2026-12-10T17:07:07Z
+++

Other projects through the runtime (ATM-919).

What to check:
- `Project` keeps the `AtmRuntime` that opened it and the `ProjectAddress` it was found at (`in_runtime`, crate-private); `state_dir()` is that runtime's; `with_state_dir` is gone. `AtmRuntime::of_project` gives the held runtime back (on the project's clock and environment), else the state folder's file runtime as before (the CLI's projects).
- `foreign::other_projects`: the runtime's workspaces' entries, each address once (a folder canonicalized), never the project itself, opened tolerantly by scheme; one that can't be opened or whose record can't be read left out, as the registry did.
- `foreign::registered_project(project, name)` returns the project opened strictly, not a folder; messages unchanged. `projects_with_key` had no caller and was removed.
- Tests: `foreign/tests.rs` (other projects: none, many, a folder in two workspaces once, itself never, one gone; registered_project's cases) on `MemoryRuntime`; `inbox/tests.rs` asked_of/asked_elsewhere; `delete/tests.rs` the other-project refusal; `runtime/tests.rs` both ways of a project's runtime.
- Left: the rest of `foreign` (rules' status, label, Lookup, find_uuid, resolve_in_other_project) reads the registry still: ATM-928.

Checks: clippy clean, 1883 unit tests, 199 integration tests, the CLI suite, test:checks (838).
