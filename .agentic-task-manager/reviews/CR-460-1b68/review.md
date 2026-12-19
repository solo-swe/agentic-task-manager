+++
id = "01a28b43-d6b3-7170-8263-c76dff501b68"
number = 460
title = "The workspace icon picker scrolls only vertically"
status = "approved"
tasks = ["ATM-1109"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T22:26:48Z
updated = 2026-12-19T04:15:40Z
+++

The workspace icon picker's grid scrolls down only.

- **The cause:** its ten columns were `1fr`, i.e. `minmax(auto, 1fr)`, so a column couldn't shrink below its square button's automatic minimum width. With `overflow-y: auto`, `overflow-x` was `auto` too, so a row wider than the box scrolled sideways.
- **The fix:** columns `minmax(0, 1fr)`, `min-width: 0` on the buttons, `overflow-x: hidden`, and `scrollbar-gutter: stable`, so the grid is as wide whether the scrollbar overlays or takes space. Icons stay square; no px literal added for spacing.
- **New test** `tests/e2e/workspace-icons.spec.ts`, in a file of its own because it launches Chromium without `--hide-scrollbars`, so its scrollbar takes space as on Windows. It also runs in WebKit (`@webkit`). It checks: no sideways overflow and none to show, the grid scrolls down, ten whole square icons a row, Chromium's scrollbar beside them. Before the fix it fails.

**Please check:** the overflow itself didn't reproduce on Linux (Chromium with a 15 px scrollbar still fit). The app on Windows and on macOS with "always show scrollbars" were not run; the report says so. Shall I start the Windows VM to check it there?

Report with screenshots: `docs/test-reports/ATM-1109/report.md`. The functional suite passes (800).
