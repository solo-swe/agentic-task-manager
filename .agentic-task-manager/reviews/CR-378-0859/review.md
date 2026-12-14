+++
id = "01a272c6-3382-7061-b953-968172090859"
number = 378
title = "The page handles the menu shortcuts on Windows and Linux"
status = "approved"
tasks = ["ATM-1024"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T04:18:41Z
updated = 2026-12-14T05:39:42Z
+++

On Windows and Linux the page now runs the menu's keyboard shortcuts itself, where it draws the menus (AppMenus).

What to check:
- `dashboard/src/lib/menu-keys.ts`: an accelerator becomes a key matched by its code with exactly its modifiers. A held key runs once, except stepping through tabs and history. In a text field the field keeps its editing keys (Ctrl+A, C, V, X, Y, Z, the arrows, Home, End, Backspace, Delete).
- `AppMenus.svelte`: a matched key's default is prevented, so the webview does nothing of its own with it. A key some other handler already took is left alone.
- `menu::system_bar`: the hidden native bar has no accelerators on Windows and Linux, so a key never runs its item twice. macOS keeps its menu bar and its shortcuts.
- `ReviewPage.svelte`: the diff's Ctrl+F is now a document capture handler, so it gets the key before the menu's Find. When the document viewer is open, Ctrl+F is the viewer's.
- The e2e fixture's menu had a stale accelerator for List. It now has Kanban Alt+Ctrl+2 and List Alt+Ctrl+3, as the real menu does.

Test report with Windows screenshots: `docs/test-reports/ATM-1024/report.md`. Ctrl+B, Ctrl+Alt+F, Ctrl+Shift+O, Alt+Left, Ctrl+Comma and F1 each ran their item in the real app. Ctrl+Alt+digit can't be typed into the VM (QEMU keeps those keys), so the e2e test covers it.
