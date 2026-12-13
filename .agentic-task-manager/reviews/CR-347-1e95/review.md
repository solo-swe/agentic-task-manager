+++
id = "01a26c69-8b5f-738f-ae15-8eda45921e95"
number = 347
title = "Git runs without a console window on Windows"
status = "approved"
tasks = ["ATM-990"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T22:39:46Z
updated = 2026-12-13T01:42:28Z
+++

On Windows the dashboard and the app opened a console window for every git atm ran (ATM-IN-53).

- `crates/atm-fs/src/git/system.rs`: git starts with `CREATE_NO_WINDOW` (0x0800_0000) on Windows. It is the one place atm starts git. The detached starts (`processes/start.rs`) already use `DETACHED_PROCESS`, which opens no window.
- `dashboard/tests/checks/no-console-windows.test.ts`: lists the files that call `Command::new` outside integration tests (these two) and checks each passes a no-console flag to `creation_flags`.

To check: on Windows, rebuild, open the dashboard and the app, refresh, and no console window should open. CI can't show it, as its tests run in a console.
