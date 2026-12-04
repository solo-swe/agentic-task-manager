+++
id = "01a23b4c-c6fe-7290-a511-b667ea3c5b72"
number = 265
title = "The review page gets the footer every page has"
status = "approved"
tasks = ["ATM-887"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:46:57Z
updated = 2026-12-04T03:47:35Z
+++

## The scan

Every page in `App.svelte`: the project's tabs (Overview, Inbox, Tasks, Code Reviews, Documents, Analysis), All projects, a task's and a document's own page, New Tab and the Workspaces screen all render in the one layout with `<Footer />` (the status bar in the app, the site footer in the browser). Help, About, What's new and Settings are dialogs over a page, which keeps its footer. **The review page was the only one without**: both its branches, the app's tab and the browser's window, left `<Footer />` out. No other styling gap turned up in the layout.

## The change

- The app's review tab: the status bar under it; the review's height leaves it its 24 px, and the bar sits right under the review, without its top margin.
- The browser's review window: the footer at its bottom, inside the window, without the page's margins.
- The review still fills the window exactly: nothing scrolls.

## Tests

e2e (`@webkit`): in both app layouts, the board, a task's page, New Tab, the Workspaces screen and a review each have the status bar with Help, its bottom at the window's; on the review, nothing scrolls. In the browser, the review window's footer, at the bottom, nothing scrolling. Checks and the functional suite pass. The screenshots of the review page change: regenerated in the release task.
