+++
id = "01a235e8-0cc1-77f1-a3e6-878eb5b2fb3a"
number = 248
title = "Tabs per workspace: open tabs per window, pinned tabs per workspace shared by the windows"
status = "approved"
tasks = ["ATM-842"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T08:38:49Z
updated = 2026-12-02T16:03:27Z
+++

Tabs per workspace (the workspaces design §3, §8).

## What changed
- **A tab is in the workspace its address names.** Tab-focused (`perWorkspace`), the window shows one workspace's tabs; `switchTo` shows the other's as the window left them (its last active tab, else its first, else New Tab there), closing nothing. A new tab (+) opens in the workspace shown, a step and a close stay within it, its last tab closed opens New Tab there, and a link to another workspace's page takes the window there. Project-focused shows every tab, as before. `dashboard.openWorkspace` uses it in the app, tab-focused.
- **Pinned tabs are the workspace's, shared by the app's windows.** The app keeps them (`windows.json` gains `pins`; a window names its `workspace` and, when a pinned tab is active, `active_pinned`). Commands `pinned_tabs`, `set_pinned_tabs` (checked: a workspace ID, the dashboard's pages, at most 50) and `subscribe_pinned_tabs` (a channel told of another window's change, never its own). The page reports a change once (`onPins`), and takes another window's (`syncPins`: matched by address; the tab shown here never moves; one no longer pinned there stays here as an open tab when it's the one shown).
- **Open tabs are the window's**; after a quit, tab-focused, a window comes back with none of its own: its workspace's pinned ones, or New Tab.
- **Migration:** an older `windows.json` (no `pins`) has each window's pinned tabs moved to the workspace each address names, each once; the window keeps its open ones and which was active.
- The sidebar lists `appTabs.shown`; places in its sections count the workspace's tabs only.
- Security doc: the new commands and the file's new fields (I25's section).

## Not in this task
*Add <project> to <workspace>* on a tab of a project outside the workspace needs ATM-840's command: moved to ATM-845 (with the dependency).

## Tests
Unit: tabs per workspace (switching, new tab, step, close, links), pins reported and synced, start from the app's pins, sidebar places; the shell's restored tabs. Rust: the migration, after a quit, the pins kept and told to other windows only, the commands through IPC. e2e: a workspace switch and back in the tab-focused layout, a pin from another window, the pin specs updated. Full e2e (718), unit (2462), app tests, clippy pass.

## To check
The behavior in the real app with two windows (pins live in both); the migration of your own `windows.json` on first start.
