+++
id = "01a2744d-0c19-72f9-8775-7ad822f3ea5c"
number = 394
title = "The Workspaces screen's machines: route and state, atm's version and platform, the workspaces using each, Reconnect, Rename, Remove"
status = "approved"
tasks = ["ATM-1042"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T11:25:36Z
updated = 2026-12-14T16:14:25Z
+++

The Workspaces screen's machines (docs/remote-projects-design.md §4, §6, §11 task 8).

## What to check

- **The list:** in the app, the Machines heading under the workspaces lists each machine. Each row shows its name, its route and its connection's state in a word or two (`machine-uses.ts`'s `stateWord`), with its mark colored by that state. While the screen shows, the page watches each machine (`machineLinks.watch`, the ATM-1039 watch), so opening the screen opens those connections.
- **A machine** is selected at `/workspaces?machine=<id>` (`address.ts`), in place of a workspace. Its detail (`MachineDetail.svelte`) shows:
  - the route and address;
  - once connected, atm's version and platform there, from whoami asked through `remote_request`, once per machine;
  - the state's words when it isn't connected;
  - **In workspaces**: each workspace listing its projects, and which ones (`ATM, LAB`, `all projects`, `all projects of games`).
- **Reconnect** is ATM-1039's `retry_machine`. **Rename** works in place: Enter saves, Escape leaves it as it was. Projects' marks follow the new name after a reload.
- **Remove machine** removes the machine at once, with no question (design §4, from CR-382). The screen then says what it did: "Build box is removed, and its projects from Work. Nothing on Build box changed." The sidebar loses its projects.
- **The workspaces using a machine** come from the app: `list_machines` now also answers `uses`. That is atm-lib's new `Machines::uses`, read from the workspaces' files without opening a workspace (`list_projects` would record the last opened one) and without asking any machine.
- **whoami** now says `os` and `arch` (Rust's `std::env::consts`). It moved into a function of its own in atm-api (`serve_request` was over clippy's line limit). Nothing else of the server's identity changed.
- **Help:** a bullet on the machines, and where corridor's bridge is on a machine (`~/.local/share/corridor/`, from corridor's design §6) for whoever wants it gone.

## Not done, a question for you: forgetting the host key

The task and design §4 say a removed machine's pinned host key is forgotten. corridor 0.4 has no call for that. Its design §4.2 says its known_hosts file is "only added to", and `trust_host_key` is the only host-key call on `Client`. I didn't have atm edit corridor's file behind its back. Two ways forward:

1. **A corridor release with `forget_host_key`** (or the same as a free function on the protocol's name and the target), which atm then calls from `Machines::remove`. This is corridor's own rule changing, so it's your call.
2. **Leave the key pinned.** Adding the machine back then connects without asking for the fingerprint again. Design §4 would change to say so.

The design's As built note and the test report say it isn't done.

## Tests

- **atm-lib:** `the_uses_are_each_workspaces_remote_entries_in_order`.
- **app:** `a_machine_is_renamed_and_removed` now checks `uses`, before and after the removal.
- **atm-api:** `the_page_whoami_and_the_version_are_this_servers`, with `os` and `arch`.
- **CLI suite:** `serve.test.mjs`'s whoami expectation now includes the platform, Node's names mapped to Rust's. Prettier isn't run on this file: it already fails `prettier --check`, as before.
- **dashboard unit:**
  - `machine-uses.test.ts`: the uses, the detail line, the platform names and each state's words;
  - `machine-list.test.ts`: the store, rename, remove and a refusal;
  - `api-machines.test.ts`: `machinesInUse`, `machineFacts` (each malformed answer), `removeMachine`;
  - `address.test.ts`: `?machine=`, alone and with a workspace's parameters.
- **dashboard component:**
  - `WorkspacesPage.component.test.ts`: 10 tests for the machines;
  - `AddMachineDialog.component.test.ts`: the list is read again once a machine is added.
- **e2e:** `machines.spec.ts`, 4 tests. The fixture answers `uses`, `remove_machine` and whoami through `remote_request`.
- **UI test report:** `docs/test-reports/ATM-1042/report.md`, with 7 screenshots.

## Checks

- svelte-check: 0 errors.
- ESLint: clean.
- Prettier: run on the changed dashboard files.
- dashboard unit tests with coverage: 1943 passed.
- dashboard integration: 778 passed.
- dashboard checks: 928 passed.
- e2e functional (`--project svelte`, without the screenshots): 725 passed.
- Rust tests (atm-api, atm-lib, app): 1373 passed.
- `serve.test.mjs`: 57 passed.
- clippy: clean.
- `cargo fmt`: applied.
- Not run: `cargo make coverage-rust`.
