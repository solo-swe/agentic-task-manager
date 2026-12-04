+++
id = "01a23d63-379d-7087-a757-fd59341eeb70"
number = 268
title = "Reopen Closed Tab (⇧⌘T): the tabs closed, each workspace’s last 25"
status = "approved"
tasks = ["ATM-889"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T19:30:42Z
updated = 2026-12-04T03:48:04Z
+++

Reopen Closed Tab, as Chrome's ⇧⌘T.

## How

- `app-tabs.svelte.ts`: each tab closed (×, ⌘W, Close Other Tabs, a project removed from a workspace) is kept, a copy with its address, its own history and pinned or not, and the tab it was before. Each workspace keeps its last 25. Kept over a reload of the page (with the tabs, in the window's session storage), never over a quit: the app starts the tabs again without them.
- `reopen()`: the last closed in the workspace shown, opened again before the tab it was before (or at its section's end), pinned among the pinned if it was, shown, with a new ID (IDs are never reused); a closed tab that was before it follows its new ID.
- `tab-actions.ts` `reopen`, the app's **File ▸ Reopen Closed Tab** (`CmdOrCtrl+Shift+T`, right after Close Tab), and the page's handler.

## To decide

- The menu item is always there and does nothing with nothing to reopen. The task asked for it to be off then; that needs the window's menu state to carry it (as Show Sidebar's check is), a small follow-up if you want it.

## Tests

- Unit: order (last closed first), place, history and Back, a new ID, pinned back among the pinned and reported; 25 a workspace and each workspace's own; kept over a reload, not when the app starts the tabs, something unreadable kept; the action going there, and nothing with nothing closed. The menu action runs `reopen`.
- The app's menu tests (every action one item, no shortcut twice).
- e2e in both layouts: two tabs closed, ⇧⌘T twice brings them back in turn where they were, the reopened one with its own Back; Close Other Tabs then ⇧⌘T twice; once more does nothing. Checks, unit tests, clippy and the functional suite pass.
