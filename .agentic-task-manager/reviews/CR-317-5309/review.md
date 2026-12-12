+++
id = "01a26408-8193-7726-8b0a-a4ae97185309"
number = 317
title = "Unit coverage: the processes a part of the runtime"
status = "approved"
tasks = ["ATM-954"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T07:36:48Z
updated = 2026-12-11T07:39:10Z
+++

The machine's processes become a part of the runtime, so atm service, claim hold and migrate's old dashboard cleanup are unit-tested on fake processes.

What to check:

- `Processes` (atm-common, `processes.rs`): the questions atm asks of processes, `ProcessIdentity` moved from the CLI, `FakeProcesses` for tests. Are the fake's semantics right? A signal ends a process per its `Ending`, a started process gets a pid from 1000.
- atm-fs `processes/`: `SystemProcesses` and its adapter files, each at most 40 code lines with no rule in it, on the allowlist, run by atm-fs's integration tests. atm-lib now depends on atm-fs (the layer rule and layered-architecture.md say so).
- atm-cli `maintenance.rs`: `DashboardService` (the runtime's state folder, processes and clock). Its tests are in `maintenance/tests/service.rs`. `process.rs`, `detach.rs` and their integration tests are gone.
- `claim hold` and the claim watcher on the runtime's processes, in `claim/tests.rs`.
- atm-api: `ports.rs`, `server.rs` and `stop_signal.rs` as adapters. The `[::1]` decision is `with_ipv6`, unit-tested. The stop signal is now listened for before the record is written. Its new integration test raises a SIGTERM in the test process.
- I24 in `security-invariants.test.ts` follows the starts to `start_detached`'s callers. `report.mjs` skips an adapter that is `only_on` another platform (windows.rs).
- Floors: cli 95.82, api 99.94, common 99.8, db 98.12, lib 99.01.

Checked: clippy, fmt, the workspace's tests, coverage-rust and coverage-combined, the repository checks, the CLI suite.
