+++
id = "01a2303c-7308-744d-9a74-e1fb83c5780d"
number = 214
title = "Tab-focused sidebar: New Tab, Pinned and Open"
status = "approved"
tasks = ["ATM-807"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T06:13:17Z
updated = 2026-12-01T06:57:22Z
+++

The tab-focused sidebar (docs/tab-focused-layout-design.md §5.1, §5.2): the window's tabs, after Arc's. It replaces 0.44.0's sidebar (the scope and its items), which goes in both layouts (§7).

- **From the top:** Back, Forward and the sidebar button in its top strip; **New Tab** (the chooser, `/new`, a new open tab at the bottom); **Pinned**; a line; **Open**. Pinned takes at most half the height, then scrolls itself; Open scrolls in the rest. Empty, Pinned says how to pin.
- **A row:** its page's icon and title (the strip's titles: `ATM - Tasks`, `ATM - CR-171`), the project's color as a mark at its left edge (ATM-795's colors), the page's badge (Inbox: its items; Code Reviews: the reviews waiting on you, summed for All projects; a review: 1 while it waits on you), × on hover. A click shows the tab; a middle click closes it. The row is a `role="tab"` button under the drawn parts, as the strip's tabs are, so the right-click menu finds it.
- **Moving:** drag within a section, or between Pinned and Open (dropped on a row: before it; on a section's free space: at its end). Right-click ▸ **Pin / Unpin**, added to the tab menu's items (Duplicate, Move to New Window, Copy Link, Close, Close Other Tabs). Close Other Tabs now leaves the pinned tabs, as browsers do.
- **Hidden:** a rail of the tabs' icons, pinned first, a line between; pointing at it shows the sidebar over the page (ATM-771's behavior, kept).
- **The title bar:** tab-focused has no strip; the bar over the page shows the tab's title and icon, and drags the window.
- **The model:** a tab's `pinned`; pinned tabs always first in the list; `place(id, pinned, at)`; a drag along the strip stays within its section; a tab opened from a pinned one goes first among the open. Kept over a page reload (sessionStorage).
- **Grouping:** one Open section with the color mark only, as §8.3 proposed.

Worth a look: keeping pinned tabs on quit, and pinned icons in the project-focused strip, are ATM-808's (I updated its description with what is left). Since project-focused is the default, `asApp()` in the e2e specs opens project-focused, and its + now opens All projects: the specs that used the old sidebar, or + for the chooser, now use the chevron and item tabs, or open tab-focused.

**Tests:** unit: the model (pin, unpin, a place in a section within bounds, a strip drag kept in its section, opening from a pinned tab, kept over a reload, an old mixed list put back in order), the row badges as a table, the sections, the menu's Pin and Unpin and Close Other Tabs, the title bar tab-focused, the sidebar component (rows, the selected one, badges, color marks, click, ×, middle click, New Tab, drags within and between sections, resize, the rail, peeking, focus, Escape). e2e: the sidebar (New Tab and the chooser, rows, Pin and Unpin from the right-click menu, ×, full height, hide and show; WebKit too), drags, a narrow sidebar with many pinned tabs, the rail, full height. `pnpm run check`, the unit tests (2261) and the full functional e2e (676) pass.
