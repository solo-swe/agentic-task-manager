+++
id = "01a235d6-3ccd-7663-b631-f2e69d5ff513"
number = 247
title = "Workspace name, icon, color and order: atm-db, atm-lib and atm workspace edit/move"
status = "approved"
tasks = ["ATM-839"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T08:19:22Z
updated = 2026-12-02T15:59:58Z
+++

A workspace's look and the workspaces' order, in atm-db, atm-lib and the CLI (the workspaces design §4.1, §8).

## What changed
- **The look:** each workspace's file may hold `name` (as shown; the ID stays), `icon` (one emoji) and `color` (the projects' palette by name: green, blue, purple, orange, pink, cyan, yellow, red). `FileRegistry::look` / `edit_look`: set, or cleared with an empty value; checked (a name of 1 to 64 characters without control characters; an icon of at most 10 characters, none an ASCII letter, digit, space or control, at least one outside ASCII, so flags, joined emoji and skin tones pass).
- **The order:** `workspaces/.order.json` (the dot keeps it from being a workspace, and the folder's watchers see it). `ordered_workspace_ids`: the listed ones, then the rest as before. `move_workspace`: before another, or to the end. A rename keeps its place, a delete drops it.
- **atm-lib:** `Workspaces::ids` and `summary` follow the order; the summary carries each look (so the API's `api/v2/workspaces` and the app's `list_workspaces` do); `edit` and `move_before`.
- **CLI:** `atm workspace edit <w> [--name] [--icon] [--tint]` and `atm workspace move <w> [--before <other>]`; `list` shows the look. **`--tint`, not `--color`:** atm's global `--color` (the terminal's) takes that name, and clap can't have both.
- **Docs:** `docs/agent/commands.md` (the user's to run), multi-project-api.md §2.8 and §5.1, the design's §4.1.

## Tests
atm-db: the look (set, kept with projects, cleared, emoji forms, each refusal, default's name, an unknown workspace) and the order (moves, refusals, rename, delete, a new one). CLI scenarios for edit, clearing with `--json`, the refusals, move, its refusals. clippy, fmt, the crates' tests and the whole CLI suite pass.

## To check
`--tint` as the flag's name; the icon check (a heuristic without a Unicode segmentation crate).
