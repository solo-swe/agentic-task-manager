+++
id = "01a2307f-f999-7591-86f1-e4f28be78c6f"
number = 216
title = "Pinned tabs kept on quit; open tabs close on quit tab-focused; pinned icons in the strip"
status = "approved"
tasks = ["ATM-808"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T07:27:03Z
updated = 2026-12-01T07:50:07Z
+++

Pinned tabs kept on quit, and open tabs closing on quit in tab-focused (docs/tab-focused-layout-design.md §5.4, §7, §8.4, §8.5).

- **What the app keeps** (`windows.json`, T-518): each window's tabs now carry `pinned` (how many of the first are pinned) and `open_close_on_quit` (the tab-focused layout's). Both default to off, so a file from before reads as it was. `Tabs::checked` counts as pinned only the pinned tabs that survive the address check.
- **After a quit** (`Tabs::after_quit`, applied only when the app starts from the file): tab-focused, a window comes back with its pinned tabs only. The active one comes back if it was pinned, else the first. With none pinned, it opens one tab on New Tab (§8.5). Project-focused, every tab comes back, as before. A Reload isn't a quit and keeps every tab (`Session::reloading` is unchanged). Closing the last window counts as a quit, as it did already (it is the window kept).
- **The page:** `appTabs.kept` sends the pinned count. The layout effect adds `open_close_on_quit` from the layout and saves again when the layout changes. The tabs brought back are pinned again, recounting any dropped as not a page.
- **Project-focused strip:** pinned tabs come first, compact: their icon only, with the title on hover and for screen readers (the active one's still the `#dashboard-title` heading), and no ×. A `compact` prop on `TitleBarTabs`. Right-click ▸ Pin / Unpin now in both layouts.

Worth a look: the rule for the quit is the app's, and the page only says which layout it is in, so a crash or a forced quit gets the same rule. The strip's drag measures in tab widths, so a compact pinned tab moves by a full width. A drag stays within its section (ATM-807), so this only changes how far you drag among the pinned tabs.

**Tests:** Rust: pinned counted among the tabs that stay, a file from before, the round trip; after a quit as a table (active pinned, active open, none pinned, all pinned, project-focused); a Reload keeps the open tabs; the app's command answers the new fields. Page: `kept` and a start with pins, an old answer without them, `restoredTabs` recounting dropped tabs, the compact pinned tab in the strip, Pin in the menu. e2e: Pin in the strip (first, compact, no ×, its name, saved pinned, Unpin); tabs coming back pinned in the sidebar, then compact in the strip after switching layout, with `open_close_on_quit` following the layout. `pnpm run check`, unit tests (2264), the app's Rust tests (127), clippy, and the full functional e2e (679) pass.
