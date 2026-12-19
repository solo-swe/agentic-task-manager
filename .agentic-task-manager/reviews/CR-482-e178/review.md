+++
id = "01a29068-9c6f-7302-b0a7-0200bf9ce178"
number = 482
title = "The sidebar's project headers keep their height when the tabs fill it"
status = "approved"
tasks = ["ATM-1148"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T22:25:04Z
updated = 2026-12-19T22:36:02Z
+++

With the tabs grouped by project, once Open held more tabs than it had room for, the project headers shrank to a sliver (24 px down to 6 px) instead of the section scrolling.

**Cause:** a sidebar section is a flex column that scrolls, and its children could shrink. A header has a fixed height and `overflow: hidden`, so its minimum size is 0, and the browser shrank the headers before it scrolled.

**Fix:** `Sidebar.svelte`, one rule: a section's children don't shrink (`flex-shrink: 0`).

**To check:**
- The new e2e test in `app.spec.ts` (ATM-1148, tagged @webkit): 21 grouped tabs from two projects in a 1200×500 window. Each header is 24 px and not clipped, each tab keeps its height, and Open scrolls. It failed before the fix.
- The test report, before and after, minimal and card tabs, dark and light: `docs/test-reports/ATM-1148/README.md`. The card-tab shots look the same as the minimal ones: the tabs used are list and progress pages, so the card style isn't really exercised.
- Pinned's "half the height, then it scrolls" and the Projects rows' third are unchanged; the narrow-sidebar test still passes.

**Checks:** unit tests (2326), repository checks, svelte-check and ESLint pass. The functional e2e suite passes, apart from the local screenshot font differences, and one zoom test in `reviews.spec.ts` that timed out under the full run's load and passes alone. The new test has passed in Chromium only so far: my WebKit run turned into a full-suite run whose output was cut off, so it hasn't been checked in WebKit.
