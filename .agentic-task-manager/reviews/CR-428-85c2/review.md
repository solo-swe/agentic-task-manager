+++
id = "01a27cec-3d09-7049-b067-bd82d35785c2"
number = 428
title = "A remote project's notice in the footer, a footer of one line"
status = "approved"
tasks = ["ATM-1093"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T03:36:26Z
updated = 2026-12-16T04:55:57Z
+++

## What changed

- **The notice moved.** A refused workspace change (a reorder of the sidebar's projects, a move from a project's right-click) now shows only in the footer, as an alert. It no longer shows under the workspace switcher at the sidebar's foot. The footer already had a copy, so the notice used to show twice.
- **The footer is always one line**, in the app's status bar and in the web's footer:
  - Parts without room are cut with `…`, in this order: the brand and the copyright first, then the notices.
  - The version and the links are never cut.
  - A cut part keeps a few letters, so its `…` still shows.
- **Hovering a cut part shows its whole text.** `ui/cut-title.ts` is an attachment that sets the part's title to its whole text only while it is cut, and checks again when the part's size or text changes.

## Please check

- The test report, `docs/test-reports/ATM-1093/report.md`, with screenshots from Chromium and WebKit.
- Whether the cut order is right: the copyright and brand go before a notice.

## Tests

- Unit tests: 2085 pass (cut-title and the Footer and WorkspaceSwitcher component tests are new or changed).
- Integration tests: 810 pass. Repository checks: 951 pass. svelte-check, ESLint and Prettier are clean.
- The two new e2e tests ran 3× each, the app's in both engines. The whole functional suite: 757 pass.
- The screenshot baselines may move slightly where a footer shows. They are regenerated in the release task.
