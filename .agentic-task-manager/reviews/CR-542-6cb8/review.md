+++
format = 2
id = "01a2aca1-ddf5-7012-8a64-e936a81d6cb8"
number = 542
title = "Shortcuts 1: every sidebar entry by its number"
status = "approved"
covers = ["ATM-1319"]
author = "claude:1e915263"
reviewers = []
baseline = "9c7be4854163c16b4938fd6b3d6ca763cd79bea3"
created = 2026-12-25T09:56:59Z
updated = 2026-12-25T19:26:14Z
+++

Shortcuts 1 (docs/keyboard-shortcuts-design.md §3.1): ⌘1 to ⌘8 (Ctrl elsewhere) select the sidebar's entries in the order shown. The Projects rows come first, then Pinned, then Open, each grouped by project where its layout says. ⌘9 selects the last entry.

To check:
- tab-rows.ts: `shownSections` is now the one order the sidebar renders and the keys count, and `numberedEntry` picks the nth entry, 9 being the last. Sidebar.svelte uses `shownSections` in place of its own grouping.
- tab-actions.ts: `selectRow` is gone. The layout picks the entry and calls `select`, which does nothing for the tab already shown.
- With nine or more rows, ⌘9 is now the last entry, not the ninth row, as in browsers.
- Tests: unit tests of each section's numbering, an empty or short sidebar, and 9 as the last entry. The e2e spec goes through the rows, two open tabs, and ⌘9.
