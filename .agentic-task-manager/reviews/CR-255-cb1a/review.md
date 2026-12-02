+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "open"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-02T17:19:56Z
+++

The Workspaces screen (docs/workspaces-sidebar-design.md §5.1, §5.1.1): every workspace, the same page in the app's two layouts and the webapp.

## What changed
- **The page** at `/workspaces`. `?w=<id>` selects a workspace (else the one shown), `&add` opens its Add project…, and `?draft` starts a new one. It is wired where `/new` is: the server's pages (`pages.rs`), the app's deep links (`links.rs`), the dashboard's address and routes, `App.svelte`, and the e2e server. The flag is `draft`, not `new`, which is the New Tab page's path key; the Workspaces menu's addresses (ATM-846) use it too.
- **Left:** every workspace in the user's order, by its mark and name, with its project count and "active" on the one shown. Drag one, or Alt+↑/↓, to move it. New workspace sits at the bottom.
- **Right, a workspace** (`WorkspaceEditor.svelte`):
  - **Make active** (disabled for the active one). In project-focused and the webapp the screen stays, now in that workspace (`/w/<w>/workspaces?w=<w>`). Tab-focused, the window switches to that workspace's tabs, as the switcher does.
  - **Its look:** name, icon and color, each saved as it changes.
  - **Its projects:** a missing one is marked. Remove appears on hover or focus.
  - **Add project…:** the projects other workspaces list that this one doesn't (not missing), each added by its ID there.
  - **Remove missing projects:** in the app; the webapp shows it disabled, as there is no server route.
  - **Delete workspace…:** not for `default`.
  - **Confirmations:** Remove and Delete ask first, saying folders and tasks stay, and how many projects a workspace lists. Each also says how many of its open and pinned tabs in this window will close; on Confirm they close.
- **Right, a new workspace** (`WorkspaceDraft.svelte`):
  - The name is focused and required. It must be unique by the ID it makes or another workspace's name; the ID is the name in lowercase, other characters made `-`.
  - The icon is empty, so the mark shows the initial. The color follows the first unused one until you pick.
  - Projects to add are optional.
  - **Create** makes it, adds those picked, and makes it active. **Cancel** drops it; nothing is written before Create.
- **A new read for the screen:** `GET /api/v2/workspaces/<w>/members` and the app's `workspace_members`.
  - They return a workspace's entries (ID, name, folder, missing) through atm-lib's new `Workspace::members`.
  - Unlike `…/<w>/projects` they don't mark the workspace opened, and they read no task data beyond whether the task file is there.
  - `atm-db`'s `is_missing` is now public for it.
- **Client:** `api/workspace-changes.ts` sends the changes, through the app's commands or the server's routes with the session token, and reads the members. `workspace-screen.ts` holds the rules: IDs, draft problems, colors, drop order, known projects, tabs closing.
- **Docs:** `multi-project-api.md` (§2.7's page, §2.8's members read); `security-architecture.md` (I11's v2 reads, I27, and an entry).

## Tests
- **Unit:**
  - `workspace-screen.test.ts`: IDs, draft problems, the first unused color, drop and step order, known projects, the tabs a removal closes.
  - `address.test.ts`: the screen's address read back and written.
- **Component** (`WorkspacesPage.component.test.ts`, 13):
  - the list, the active one, Make active, the look's saves;
  - removing and deleting after asking, `default` without Delete;
  - adding a known project; the webapp's disabled prune and no folder way;
  - Alt+arrows; an unknown workspace;
  - the draft: focused, no name, a duplicate name, the suggested color, Create with a project, Cancel.
- **Rust:** the members route (listed, not opened, 304, 404); the app's command answering the route's and moving no `recent.json`; `pages.rs` and `links.rs` take `/workspaces`.
- **e2e** (`workspaces-screen.spec.ts`): create with a project, add then remove, change the look then delete, move with Alt+↑. The e2e harness now plays the workspaces' writes and members.
- **Checks:** clippy, the crates' tests, the CLI suite, the check, 2596 unit tests and the full functional e2e (733) pass.

## Not here
- **A folder as a project:** the commands and the server are ready (ATM-840), but the app has no native folder picker. That needs `tauri-plugin-dialog`, a new dependency (asked in CR-251). On your yes, Add project… gets "A folder…" in the app, with the set-up confirmation.
- **Show in Finder:** the app opens only web and mail links today (`open_url`). Showing a folder needs the opener's reveal, a new permission to decide on.

## To check
- How the screen looks in each layout. In tab-focused, Make active and Create switch to the workspace's tabs, so the screen stays in the old workspace's tab. Is that right, or should the screen follow?
