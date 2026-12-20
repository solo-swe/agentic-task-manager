+++
id = "01a28ab5-279a-76f5-b1b6-db111e9ef7ba"
number = 452
title = "Closing a tab returns to the tab you were on before"
status = "approved"
tasks = ["ATM-1117"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T19:50:57Z
updated = 2026-12-19T03:30:52Z
+++

Closing the active tab in the app now shows the tab you used last that is still open, as Firefox, Chrome and VS Code do. Before, it showed the tab beside it. Open a review from a frozen board and close it, and you're back on the board, not on whatever tab came next. The report, with screenshots, is `docs/test-reports/ATM-1117/report.md`.

**What to check**

- `AppTabs` (`app-tabs.svelte.ts`):
  - It keeps a plain list of the tab IDs shown, the one used last at the end, at most 100. It isn't `$state`, since nothing drawn reads it.
  - `#show` adds to the list. When the active tab got there another way (a start), it is added first, so it counts as used just before.
  - `close` drops the closed tab from the list. When the closed tab was active, it shows the last one used among those still shown; with none, a neighbor, as before.
- Pinned and Open tabs alike, rows too. A tab of another workspace is never gone back to, since only the tabs shown are candidates.
- The list isn't kept over a reload or a restart: the first close after one goes to a neighbor, as the task allows.
- A reopened tab (⇧⌘T) gets a new ID, so closing it goes back to the tab it was reopened from.
- The browser's dashboard has no tabs of its own; nothing changes there.
