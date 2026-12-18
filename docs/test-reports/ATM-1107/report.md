# ATM-1107: a remote project removed from a workspace, in the app and with atm

## atm

This checkout's atm (`target/debug/atm`) ran on a private state folder (`ATM_STATE_DIR`). Its `machines.json`
listed `box` (Build box), and its `default` workspace listed three of box's entries: `atm` of box's workspace
`work`, `atm` of its workspace `default`, and all of its workspace `games`. No connection to the machine was made
(there is none to make: `box.lan` doesn't exist).

| | Command | Result |
|---|---|---|
| 1 | `workspace remove-project --machine box ATM` | Refused, exit 2: `the workspace lists 2 entries for ATM: atm of work, atm of default; name its workspace there with --server-workspace`. Nothing changed. |
| 2 | `… --machine box ATM --server-workspace default --dry-run` | `[dry-run] would remove atm of default on Build box from the workspace default` |
| 3 | `… --machine box ATM --server-workspace default` | `Removed from default: atm of default on Build box. Nothing on Build box changed.` |
| 4 | `… --machine 'Build box' ATM` (the machine and the project by their names) | `Removed from default: atm of work on Build box. Nothing on Build box changed.` Only one entry was left, so no `--server-workspace` was needed. |
| 5 | `… --machine box atm` again | Refused, exit 1: `default doesn't list atm on Build box (see atm workspace projects default)` |
| 6 | `… --machine box --all --server-workspace games default --json` | `{"workspace": "default", "machine": "box", "server_workspace": "games", "project": null}` |
| 7 | `workspace projects default`, `machine list` | No projects left. Box is still listed, in no workspace. The workspace file has no `machines` key left: a machine's group goes with its last entry. |

This run found a bug that the unit tests missed, and it is fixed here. Without `--server-workspace`, the first
version looked only in the machine's `default` workspace. So `remove-project --machine box ATM` refused an entry
from box's `work` workspace, which `workspace projects` listed. Now an entry is found in whichever of the machine's
workspaces lists it, and only several matches are refused. The refusal says what tells them apart: their IDs, their
workspaces there, or either.

## The app

The real app with a real machine needs the Docker harness (`tests/remote-e2e/`), which wasn't run. These screens
are the built dashboard in Chromium (Linux), with the e2e fixture playing the app's commands (`asApp()`) and a
machine, Build box. The default workspace lists `atm` of its workspace `work`, and all of its workspace `games`.

| | What was done | Result |
|---|---|---|
| 1 | The remote project's tab open, then a right-click on its sidebar row | The menu has *Copy path on Build box*, then *Remove from default…*, set apart by a line. The menu is drawn over the sidebar. Before this task it was drawn under it, its left half hidden (below). |
| 2 | *Remove from default…* | The Workspaces screen opens on default and asks in ATM's card: *Remove ATM on Build box? It leaves default only. Nothing on Build box changes, and the machine stays in your machines. Its 1 open tab in this window closes.* Cancel has the focus. |
| 3 | Cancel, then the × on the *All projects of its games workspace* card | The same question, in that card: *They leave default only.* No tabs note, as no open tab is of games' projects. |
| 4 | Remove on both, then the app's notice of the workspace's change | Both cards are gone, the project count is 1, and the sidebar no longer lists the project. Its tab was closed. |

![1: the remote project's right-click](01-right-click.png)

![2: asked in its card on the Workspaces screen](02-asked.png)

![3: all of a machine workspace's, asked](03-all-asked.png)

![4: both removed](04-removed.png)

Two things fixed on the way, both found while taking these screenshots:

- **The right-click menu was under the sidebar it opened from.** Bits UI leaves the inline `z-index` of the menu's
  positioned wrapper at `auto`, so the menu's own `z-index: 200` had no effect against the fixed sidebar's 30. The
  wrapper now takes the layer (`AppContextMenu.svelte`). This was there before this task, for every sidebar row's
  menu. The e2e test checks that the point at the menu's left edge, over the sidebar, is the menu's.
- **"Its 1 open tab in this window close."** The tabs note's verb now agrees with the count ("closes" for one tab).
  This came from the local project's removal (ATM-844) and is shared by both.

## Tests

- Unit (atm-common `remote_entry`): `has_key` matches a project by its ID in its machine workspace, or all of that
  workspace's; 8 cases, an unusable entry among them.
- Unit (atm-lib `machines`): `remove_from_workspace` covers these cases:
  - another server workspace;
  - a project by its ID;
  - an entry gone already;
  - all of one workspace's;
  - a machine the workspace doesn't list;
  - the group going with its last entry;
  - the machine staying;
  - a workspace that isn't there.
- Unit (atm-cli):
  - `the_entry_removed_is_the_one_listed_by_its_id_or_name_or_all_of_one_workspaces` (9 cases) and
    `several_entries_found_are_refused_saying_what_tells_them_apart` (4 cases);
  - the command, with a dry run, by names, `--all` with and without `--server-workspace`, JSON, and no connection;
  - its 8 refusals, each removing nothing.
- CLI scenarios (`machines.json`): `--machine nope --all`, and `--all` without `--machine`.
- App (`commands/machines/tests.rs`): `remove_remote_project` removes by ID and all of a workspace's, answers
  `removed: false` for an unknown entry, keeps the machine, and refuses a workspace that isn't there. Its binding
  and capability are checked by the app's own tests.
- Dashboard unit tests:
  - `workspace-changes`: `removeRemoteEntry` is app-only and refuses a dotted ID.
  - `workspace-screen`: `entryAsked` has 6 cases, and `remoteClosingTabs` closes only the tabs whose project no
    other entry lists.
  - `project-menu`: the remote project's items, with its path known and unknown.
  - `WorkspacesPage`: 7 tests:
    - the row asks, then removes;
    - all of a workspace's;
    - Escape;
    - one question at a time;
    - a refusal shown;
    - `&remove=<page ID>` for its own entry and for an all-entry;
    - none for a project not listed.
- e2e (`remote-projects.spec.ts`):
  - the right-click's items, with the menu over the sidebar;
  - the removal from the right-click, naming the tab, with the project then gone from the sidebar;
  - the removal from the row, with Cancel removing nothing.
