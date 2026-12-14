+++
id = "01a273f7-1bf0-7733-851e-a318b2a35c40"
number = 389
title = "The app's machine commands"
status = "approved"
tasks = ["ATM-1036"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T09:51:44Z
updated = 2026-12-14T09:59:04Z
+++

The app's machine commands (docs/remote-access-design.md §5.3, flows 1 to 3).

**What to check**

- **Adding a machine** (`Machines::add`, `add_machine`): the form is checked first (host, user, port, name), then the connection opens under the machine's would-be ID, unsaved, and asks `__atm/whoami`. The machine is kept only once atm answers. A failure, a refusal or another server keeps nothing and closes that connection. The connection's states are told on the page's channel meanwhile.
- **A new host key** (corridor 0.4's `Error::HostKeyUnknown` and `Client::trust_host_key`, from its public docs and source): the add stops with `{outcome: "host_key_unknown", fingerprint}`. Adding again with `fingerprint` trusts that key on the same connection (corridor's own known hosts), then goes on. A fingerprint nothing waits on is `Invalid`.
- `MachineLink` gains `trust_host_key`. The real adapter is split in two so each stays under 40 lines: `corridor_client.rs` (the connection) and `corridor_opener.rs` (opening one over ssh). Each has its own entry in `floors.json`.
- `tell_states` now tells the current state before it returns, so a short add still tells it.
- The old store-only `add` is now `keep`, used once a machine answered and by tests.
- **`machine_projects`** (`Machines::catalog`): `api/v2/workspaces`, then each workspace's projects, through `request`. The answers are read leniently (`machines/catalog.rs`). Projects already listed here are marked: by their folder, or all of their workspace's.
- **`add_remote_projects`** (`Machines::add_projects`): the chosen projects, or all of a workspace's, as one change of the workspace here. Nothing chosen, or a project without a folder, writes nothing.
- `list_machines`, `rename_machine`, `remove_machine`.
- The commands are registered in `lib.rs`, `build.rs` (its list is now a `COMMANDS` const, to keep `main` under clippy's 100 lines; the two tests that read it follow) and the main window's capability. I27's rows and checks are updated.

**Not here**: the dialog and the picker (ATM-1037, ATM-1038). Ports other than 22 are still refused (the open question about corridor's `Target::ssh`).

**Tests**: atm-lib `machines` (add: answered, not atm, failed, unreachable, host key, a race on the ID; catalog; add_projects) and `machines::catalog`; the app's `commands::machines`; atm-api's `a_host_key_no_connection_waits_on_is_refused`. Unit coverage is 100% in every crate, and `coverage-combined` passes.
