+++
id = "01a273a1-08ba-7353-8b98-abd83cf778cc"
number = 385
title = "Machines and remote workspace entries, kept by machine"
status = "approved"
tasks = ["ATM-1034"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T08:17:43Z
updated = 2026-12-14T08:20:28Z
+++

Machines and remote workspace entries, kept by machine as you decided in the task's answer ([remote projects](docs/remote-projects-design.md) §2).

**The format**
- `machines.json` in the state folder: `id`, `name`, `host`, `user`, `port`, `route` and `added_at`, with no credentials or host keys. It is written atomically under the state folder's lock, owner-only (`FileMachineStore`, atm-db).
- A workspace's file gains a key of its own, `machines`: one group per machine, in the order shown. Each group lists that machine's entries, either one project by its folder there (`workspace`, `id`, `name`, `path`) or all of one of its workspaces (`workspace`, `all: true`). `workspace` is the machine's own workspace and defaults to `default`.
- Local projects come first, then each machine's group; no order across both is kept.
- **Older atm:** checked by hand with the installed 0.49 atm, which predates this change, on a workspace file with a `machines` key and a missing local project. `atm workspace projects` listed only the local one; `atm workspace prune` removed it and wrote the file with `machines` byte-identical. A unit test also pins that a change to the local projects leaves `machines` untouched.

**Please check**
- **The checks on what reaches `ssh`** (atm-common `machine.rs`):
  - `MachineHost`: letters, digits, `.`, `-`, `_` and `:`, at most 253, not starting with `-`.
  - `MachineUser`: letters, digits, `.`, `_` and `-`, at most 32, not starting with `-`.
  - The port is a non-zero `u16`.
  - So none can be read as an `ssh` option or carry a space, quote or shell character. `user@host` and bracketed IPv6 are refused as hosts: user and host are separate fields.
- **Machine IDs:** letters, digits and `-`, at most 32, not starting with `-`. One made from the host is its first label, lowercased, and gets `-2`, `-3`, … when taken.
- **Lenient reading:** a machine without a valid `id` or `host` is left out. A group without a machine ID, or an entry that is neither kind (a newer atm's), isn't shown either. Each stays in the file as it was until its list changes, and an unknown `route` reads as none: a machine this atm can't reach.
- **atm-lib `Machines`** (`runtime.machines()`), which the app's commands (ATM-1036) and `atm machine` (ATM-1044) will call:
  - `list`, `get`, `add` (with a name check), `rename`;
  - `remove`, which takes the machine's groups out of every workspace first and then drops the machine, saying which workspaces listed it;
  - `add_to_workspace` (the machine must be listed; an entry of no known kind is refused) and `remove_from_workspace`.
  - Nothing here connects anywhere.
- **The runtime** gains a machine store, which the memory runtime shares across the runtimes it builds, as with customization.
- **Docs:**
  - the design's §2.2 has the new format and why;
  - ADR-003 has a note;
  - `multi-project-api.md` §5.1 has a line;
  - a new schema, `machines.schema.json`, generates the dashboard's `Machine`, `MachineGroup` and `RemoteEntry` types.

**Also in this change:** ATM-1032's test (already approved) had a `const { assert!(…) }` that `cargo fmt` reflowed so clippy wanted a semicolon. It is added here.

**Tests:**
- atm-common: IDs, hosts, users and names (each class of input), the derived ID, a machine's fields written and read leniently, the record's add, rename and remove; each entry kind, a group's add and take, the workspace's groups, and the older-atm compatibility.
- atm-db: both store backends, and a file or folder that can't be written.
- atm-lib: every call, its refusals, and that a refusal keeps nothing.

Clippy clean, coverage 100%.
