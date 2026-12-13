+++
id = "01a26d9f-9c39-7674-a8f8-cdb2ec0dab0d"
number = 352
title = "The process test says what each platform does to stop a process"
status = "approved"
tasks = ["ATM-996"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:18:26Z
updated = 2026-12-13T04:20:29Z
+++

CR-348 mechanism P: the atm-fs process test assumed SIGTERM, which Windows doesn't have.

## What to check

- **`crates/atm-fs/src/processes/integration_tests.rs`:** the test, renamed `a_detached_process_logs_and_is_stopped_as_its_platform_stops_one`, says what each platform does:
  - Unix: the SIGTERM is sent and the process is gone.
  - Windows: the request to stop isn't sent (`signal(pid, false)` is false: sysinfo supports only the kill there), the process runs on, and ending it (`signal(pid, true)`) stops it. This is what `atm service stop` relies on (`maintenance.rs`: no SIGTERM sent, straight to ending it).
  - Not switched off anywhere.
- **`Processes::signal`'s doc** (atm-common) says so.

## Checks

- The test passes on Linux; atm-fs and atm-common clippy clean, on Linux and for `x86_64-pc-windows-gnu`; `cargo fmt --check`.
- Windows runs it in CI on the next push.
