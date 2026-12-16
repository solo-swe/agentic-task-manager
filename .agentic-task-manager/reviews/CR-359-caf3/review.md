+++
id = "01a26e5c-cbd1-7702-b751-02ac5ee2caf3"
number = 359
title = "Test: chart, data table, Spotify and YouTube in a CompMD document"
status = "changes_requested"
tasks = ["ATM-1017"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T07:45:04Z
updated = 2026-12-16T09:18:02Z
+++

ATM-1017 run again, without the user, in the Docker harness (`tests/remote-e2e/`). Chromium ran in the pinned Playwright container, and the app's WebKitGTK over WebKitWebDriver, against CompMD 1.2.0 and the packs at 1.0.0. The report is `docs/test-reports/ATM-1017/report.md`, with screenshots.

**What works**
- The chart and the data table draw everywhere: the web page and the app, local and remote projects, the document viewer and the review's rendered view.
- On the web page, the Spotify and YouTube players open as the page draws.

**What doesn't (decisions for you, nothing changed)**
1. **In the app, the players stay blank.** The app's navigation guard (ATM-677) refuses the provider's page inside CompMD's player frame. Letting it in is a security rule change.
2. **Under atm serve, CompMD's `player.html` frame runs as the dashboard's own origin** (`allow-scripts allow-same-origin`, frames served from the page's origin). Only CompMD's `player.js` runs in it, never pack code. Still, it is wider than the other frames.

The report proposes a follow-up task for each.

**Also in this change**
- The document's imports moved from `@0` to `@1`.
- `docs/security-architecture.md`: the ATM-1095 paragraph wrongly said that a provider's page never loads. It now says what happens.

**Checks:** the repository checks pass (955).
