+++
id = "01a28b6f-dccc-72a1-bd70-3860d19767f4"
number = 463
title = "Opening something a tab already shows focuses that tab"
status = "approved"
tasks = ["ATM-1118"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T23:14:53Z
updated = 2026-12-19T03:29:54Z
+++

Opening something a tab already shows now shows that tab instead of opening a second one: a ⌘-click or middle click on a card or row, a frozen tab's link, a link's Open in New Tab, a project row's click on a page out of its tabs. In the background or not, the tab is shown, as the browser does with a tab it finds.

**The same address** (`sameAddress`, `address.ts`): the page (workspace, project, view, task, document, review) and what is over it (`?task=`, `?doc=`, `?sprint=`); a review's sub-tab, filters, search, scroll and the hash aside. The first such tab in the sidebar's order wins (`AppTabs.showing`: the workspace shown's, pinned before open).

**Not changed:** Duplicate, and a row's Open in New Tab, still make a copy (`tabActions().duplicate`, `duplicateTab` in the menus); a plain click navigates in its own tab, whatever another tab shows.

**To check:**
- `tab-actions.ts`'s `open`: the existing tab is selected through the same path as a tab click (`select`), so leaving the current one parks it as before.
- The match's cases in `address.test.ts`, the one rule it all rests on.
- e2e (`app.spec.ts`): the ⌘-click test now opens T-003 forward and T-004 again from the list (focused, not a fourth tab); the frozen board's review link a second time; a row's card again and its Open in New Tab; a review's link with its form half written shows that tab, form kept, and Duplicate gives a page with no form. `kanban.spec.ts`: a card's review link, Open in New Tab with the review open already, shows its tab.

Report with screenshots: `docs/test-reports/ATM-1118/report.md`.
