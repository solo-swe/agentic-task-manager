+++
id = "01a2921f-d230-7225-a685-12d639e92cb3"
number = 493
title = "Review page: both sidebars close"
status = "approved"
tasks = ["ATM-1139"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T06:24:48Z
updated = 2026-12-20T06:39:15Z
+++

Both sidebars close by a key as well as by their toggles, and stay as left for the review (docs/review-page-design.md §3, §5, §11).

- **Keys** (`sidebarKey` in lib/reviews/keys.ts): ⌘B (Ctrl+B) the files sidebar, ⌘⌥B (Ctrl+Alt+B) the threads sidebar. Read by the key's place (`code`), since ⌥B types ∫ on a Mac. Nothing else in the dashboard or the app's menu uses them.
- **Kept per review** (new lib/reviews/sidebars.ts): the closed sidebars are kept in session storage under the review's id, as the file tree's folds are. The same review opened again in the tab, or reloaded, shows them as left; another review opens with both.
- The page's two booleans became one set of closed sidebars; a mark clicked, or a thread's link, still opens the threads sidebar.
- The margin marks are ATM-1137's: they're in the document, so a closed threads sidebar leaves them, and its toggle stays at the diffs' edge.

Not done: the test report with screenshots this task asked for, skipped this sprint on your word.

Tests: unit tests for the keys and the storage (each class of what's kept, and no storage); a page component test for the keys and the state kept per review; the e2e toggle test extended with the keys and a reload.
