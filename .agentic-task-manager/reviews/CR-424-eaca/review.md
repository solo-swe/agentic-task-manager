+++
id = "01a27c29-c90f-7797-b3cb-ab4fe1b1eaca"
number = 424
title = "Remote projects reorder within their machine, under a header per machine"
status = "open"
tasks = ["ATM-1092"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T00:04:02Z
updated = 2026-12-16T00:04:02Z
+++

Your report: dragging a remote project in the app's sidebar showed an error. A remote row (`<id>@<machine>`) was sent to `move_workspace_project`, which only knows local projects, so atm refused it.

As decided with ATM-1091: remote projects are always grouped under a header per machine, and a project moves only within its group.

## What to check
- **atm:** `MachineGroup::move_project` and `WorkspaceRecord::move_remote` (atm-common) move a project among its machine workspace's entries. `None` means after that workspace's last entry. atm-lib's `Machines::move_in_workspace` writes it; a refusal writes nothing.
- **The app:** a new command, `move_remote_project`, added to the build list and to `capabilities/main.json` as `allow-move-remote-project`. That is a permission change, needed for the command to run from the page.
- **The sidebar:**
  - Local projects come first, then a header per machine (`.app-sidebar-machine`). The rail keeps each header's line.
  - Under its header, a row's name drops its ` @ machine`; a screen reader still hears ", on <machine>".
  - Drops, and ⌥↑ ⌥↓, stay within a row's group.
  - Rows of an *all of a workspace* entry follow the machine's order and don't move.
  - The rules are in `dashboard/src/lib/row-groups.ts`. `rowStep` was replaced by `groupStep`, and its test cases moved with it.
- **The design:** the order bullet in `docs/remote-projects-design.md` §2.2.

## Tests
- The record's move, atm-lib's, and the app's command.
- The page's call.
- The sidebar component, for headers, names, keys, drags and the rail.
- Results: Rust 1,925 unit tests, dashboard 3,782 tests (unit, integration, checks). Clippy, fmt, svelte-check, ESLint and ast-grep are clean.

## Not done
The hand check in the app with a real remote machine, with screenshots. No machine is set up in this atm, and adding one needs SSH access. Please try a drag on your remote project, or tell me which machine I may set up to test against.
