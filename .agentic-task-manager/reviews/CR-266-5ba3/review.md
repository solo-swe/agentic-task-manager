+++
id = "01a23b5c-a7f6-7447-af0b-8dd92da35ba3"
number = 266
title = "Workspace icons: 100 Lucide icons in the workspace’s color, others dimmed"
status = "approved"
tasks = ["ATM-885"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T10:04:17Z
updated = 2026-12-04T03:46:56Z
+++

Workspace icons are Lucide's, as you decided on the task: a curated 100, no emoji, no search.

## How

- **One list**, `crates/atm-common/schema/workspace-icons.json` (100 names, the picker's order). `atm_common::workspace_icons` reads it; atm-db's check accepts only those names, so `atm workspace edit --icon 💼` (or any other name) is refused, as are the server's and the app's changes. A stored icon not on the list (an emoji from before) isn't given in a workspace's look, so it shows its initial everywhere; clearing it still works.
- **The page** bundles exactly those icons (`workspaces/workspace-icons.ts`, imported by name as `Icon.svelte` does): about +29 KB, +9 KB gzipped. `workspace-icons.test.ts` keeps it equal to atm's list, so atm never accepts an icon the page can't draw.
- **The mark** (`WorkspaceMark.svelte`) draws the icon's lines in the workspace's color, inside its tinted frame; without an icon, the initial as before.
- **The picker**: its initial, then all 100 in a scrolling grid, ten a row, each drawn in the workspace's color and named on hover (`Building 2`).
- **Dimmed**: in the sidebar's switcher the other workspaces' marks at 55%, full strength on hover or focus; the `⋯` menu's entries the same, full when highlighted.
- **The app's menus** (Select Workspace ▸) label a workspace by its name alone: a menu can't draw a line icon.
- Docs: the workspace file's `icon` in `docs/multi-project-api.md`; the app command's check in `docs/security-architecture.md` (the page draws from its own data, never the file). No `docs/agent/` change.

## Tests

- Rust: the list (100 names, each once, Lucide's form) and membership; atm-db: a name set and cleared, other names and an emoji refused, a stored emoji not given and still clearable; atm-lib, atm-api and the app's tests with Lucide names; the menus' labels by name.
- CLI scenarios: `--icon briefcase` set and listed, `--icon rocket` kept on a clear, `W` and `💼` refused with the new message.
- Unit: the page's list equals atm's, each a drawing, lookup and labels; the picker's 101 choices, drawn, in the color, picking and clearing; an emoji counting as none; the switcher's and the title bar switcher's marks.
- e2e (`@webkit`): in the app, pick an icon on the Workspaces screen, see it in the sidebar's switcher drawn in its color, the other workspace dimmed and full on hover; the browser's switcher; creating a workspace with an icon. Checks, unit tests and the functional suite pass.
