+++
id = "01a229d2-6d32-77ab-beff-493d83df8d44"
number = 192
title = "ATM-788: a card’s CR link is the review’s in the app (⌘-click, right-click)"
status = "approved"
tasks = ["ATM-788"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T00:19:46Z
updated = 2026-11-30T01:56:37Z
+++

IN-6, IN-7: in the app, ⌘-click on a card's CR link opened the task, and right-click offered no review actions.

**One cause for both.** In the app, the page's one listener decides a ⌘-click (`newTabAddress`), and the right-click menu asks the same function (`menuTargetAt`). For the CR link it asked `dashboardAddress`, which accepted only `http(s):` URLs. On macOS the app's page is `tauri://localhost`, so the link to the review didn't count as one of the dashboard's pages. The function then fell back to the card around it, so ⌘-click opened the task in a new tab and the right-click menu was the task's.

**The fix:**
- `dashboardAddress` accepts the page's own scheme and host: `http(s):`, or the app's `tauri:`. It compares scheme and host rather than `origin`, which WebKit makes opaque for `tauri:`.
- `newTabAddress` resolves links from the page's URL, not `location.origin + address`, which isn't a URL when the origin is opaque. It takes the page as a parameter so the app's case can be tested.
- So ⌘-click opens the review in a new tab, and right-click shows the links menu (Open, Open in New Tab, Open in New Window, Copy Link) for the review. A plain click is unchanged.

**Security.** I14 now says `dashboardAddress` accepts the page's own scheme and host. A link in task text is still http(s), mailto or `#` first (`safeHref`), so a `tauri:` link written in text stays text. Only links atm draws itself, such as a card's CR link, gain anything.

**Tests:**
- unit: `dashboardAddress` on `tauri://localhost` and `http://tauri.localhost` pages, and refusing another host, another scheme, `atm:`, and `tauri:` from a served page. `newTabAddress` on a card: the CR link gives the review and the rest of the card the task, on both an http page and a `tauri:` page; the `tauri:` cases fail without the fix. `menuTargetAt` on the CR link gives the review's link menu.
- e2e (kanban): ⌘-click in the browser opens a new tab at the review, with the board unchanged and no details panel. In the app: ⌘-click opens a tab of its own, and right-click shows the link menu, whose Open in New Tab and Open both go to the review. The test page is on `http:`, so this covers the flow; the unit tests cover the `tauri:` scheme.

Checked: `pnpm run check`, the unit tests, and the full functional e2e (646 passed).
