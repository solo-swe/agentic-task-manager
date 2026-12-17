+++
id = "01a27d58-79c3-72f4-80e5-8e6092bb7402"
number = 429
title = "Settings: what to notify of, in which scope, and where the count shows"
status = "approved"
tasks = ["ATM-1094"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T05:34:40Z
updated = 2026-12-16T05:41:26Z
+++

Settings ▸ General ▸ Notifications: what counts as needing you, in which scope, and where the count shows.

## What changed
- **atm's summary** (`atm-lib` `summary.rs`, `view.rs`): a new `needs_you_by_scope` with the four counts for every task (`all`) and for the active sprint only (`active_sprint`). Tasks to be done with you count in either scope once their dependencies are done. In the active-sprint scope, a code review counts when one of its tasks is in the sprint, or when it reviews no task. A project without an active sprint counts every task in both scopes. `needs_you` and `needs_you_tasks` are unchanged. Added to the API schema and `docs/multi-project-api.md`.
- **The app** (`badge.rs`): `needs_you` takes the page's `NeedsYouChoice` (the kinds and the scope); the icon's count and the notifications count only what it picks.
- **The dashboard**:
  - `needs-you-choice.ts`: the choice, read from prefs as missing or malformed parts fall back to their defaults, and the counting. An older server's `needs_you` is used for either scope.
  - `NotificationsSettings.svelte`: four kind switches, All sprints / Active sprint only, then where to show it. The icon and notification switches appear only in the app.
  - The title bar: the workspace total as a badge beside the title, and `(N)` in front of the window's title (the browser's tab in the web).
  - The sidebar's project rows count what Settings picks. With the count off, the inbox questions still show (they follow the Inbox setting).

## Decided with Hakan
The notification popup stays as a fourth place. The title bar shows the workspace total. Code reviews count by their task's sprint. Tasks to be done with you follow the scope like the rest.

## To check
- The default is every kind, all sprints. That differs a little from today's icon count: tasks to be done with you outside the active sprint now count until you choose Active sprint only.
- The header's "N need you" chip, the project picker, the workspace switcher and the overview cards are unchanged.
- Test report with screenshots in Chromium and WebKit: `docs/test-reports/ATM-1094/report.md`.

## Tests
atm-lib summary tests and app badge tests (new: scopes, code reviews by sprint, the choice). Dashboard unit tests 2103 passed with coverage held; integration 815; `pnpm run check` clean; `serve.test.mjs` 57. The full e2e functional suite passed 758; the 67 screenshot tests fail only outside Docker. The two notification e2e specs passed three times in a row.
