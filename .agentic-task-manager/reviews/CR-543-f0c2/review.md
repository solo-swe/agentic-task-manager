+++
format = 2
id = "01a2acad-79e6-75e2-9e20-b39435c3f0c2"
number = 543
title = "Shortcuts 2: a project tabs by their number"
status = "approved"
covers = ["ATM-1320"]
author = "claude:1e915263"
reviewers = []
baseline = "f6e2b73c6e7b06d1cdb7cbfb7429d77d1bf26726"
created = 2026-12-25T10:09:39Z
updated = 2026-12-25T19:26:31Z
+++

Shortcuts 2 (docs/keyboard-shortcuts-design.md §3.2, §3.7): a project's tabs by their number, in the tab bar's order.

- The app (menu.rs): the six fixed view actions are replaced by one `View(TabName)`. The page reports every view of a project, the tab bar's first, each with its number (1 to 9) or none. The View menu lists them all, and each numbered tab gets ⌥⌘N on a Mac or Ctrl+Shift+N elsewhere. Reading is lenient: a bad name, an empty or long label, a number outside 1 to 9 or already taken, or a tab given twice is left out. `TabName` takes 1 to 32 lowercase letters, digits, `-` and `_`.
- The page: menuStateOf builds the tabs from shownProjectTabs. A `view` action selects that tab on a project's page and ignores a name that isn't a view. The drawn menu (Windows, Linux) also takes Ctrl+F4, Ctrl+PageDown and Ctrl+PageUp for close, next and previous tab (tabAliases), only for items the menus have.
- A behavior change to check: with the default customization only Kanban is in the bar, so only Kanban has a key (⌥⌘1 or Ctrl+Shift+1). List, Dependencies and the rest stay in View without a key until they're in the bar. Before, they had fixed ⌥⌘1 to ⌥⌘6.
- Tests: the menu per platform (numbers, keys, unnumbered tabs, none), the lenient reading, the tab name, the id round trip; unit tests of the view action, the tabs reported and the aliases. The e2e fixture builds View from the reported tabs, and app.spec.ts passes in full.
