+++
id = "01a23088-ee6e-71b2-9102-6ccc0c1dce7f"
number = 217
title = "Tab-focused clicks open the task and document pages in the tab"
status = "approved"
tasks = ["ATM-809"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T07:36:50Z
updated = 2026-12-01T07:49:57Z
+++

Tab-focused clicks open pages in the tab (docs/tab-focused-layout-design.md §5.2, §8.2: the task's page in place, the browser's way).

- **One rule, in the dashboard state:** tab-focused, on a project's page (not a task opened over All projects), a task and a document open their own page in the tab: `/projects/<id>/tasks/<key>` and `/projects/<id>/documents/<path>`. Back returns to where they were opened from. Project-focused and the webapp keep the details and the viewer over the page, as before.
  - `showDetail` (a card's and a row's click, what needs you, a task link in the details) and `taskAddress` (their links, for ⌘-click and Copy Link).
  - `openDocument` (a document link in task text, the viewer's links) and a new `documentAddress` (the Documents page's rows, so ⌘-click opens the page in a new tab).
  - A review page's task links: this project's task opens its page, not its details over the review.
- **Review links** already open the review's page in place, in every layout (ATM-686), so nothing changed there.
- **The e2e fixture** answers the app's `project_documents` and `document` commands from the documents its HTTP routes serve, so the app's specs can open a document.

Worth a look: on the task's page, a link to another task or a document opens that page in place too, so Back walks back through them.

**Tests:** unit (as the app): tab-focused, a card opens the task's page and its link names it, a document its page, a task over All projects still over the page; project-focused, the details and the viewer as before. e2e in both layouts: a card (the task's page and Back, or the details), a document from the Documents page (its page and Back, or the viewer). `pnpm run check`, unit tests (2268) and the full functional e2e (681) pass.
