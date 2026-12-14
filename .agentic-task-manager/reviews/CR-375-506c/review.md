+++
id = "01a271a9-31e5-730a-91ab-43297635506c"
number = 375
title = "Windows keeps the system title bar"
status = "approved"
tasks = ["ATM-1026"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T23:07:23Z
updated = 2026-12-13T23:17:11Z
+++

On Windows the app keeps the system's title bar, as decided in CR-372. Snap layouts, the buttons, dragging and the double click are all Windows' own. The page's two rows (menus and tabs) sit under the title bar.

## What changed
- **`app/src-tauri/src/windows.rs`:** the shell tells the page `system_title_bar` (true on Windows). The window is undecorated only when the page draws the whole frame (`page_draws_frame`), which now means Linux only.
- **Dashboard:**
  - `shell.ts` adds `system_title_bar` and `pageDrawsFrame`.
  - `AppTitleBar` draws window buttons only when the page draws the frame. Neither it nor the sidebar's top strip starts a drag (or a double-click maximize) under the system's title bar.
- **`docs/app-desktop-ui-design.md` §2:** says it's built.

## Tested
- In the Windows 11 VM, on the installed release build: snap layouts on hover, Alt+Space, double click to maximize and restore, dragging, the page's row not dragging, and the menus. The report has the screenshots: `docs/test-reports/ATM-1026/report.md`.
- Unit tests: the shell for each platform and `page_draws_frame` (Rust), `pageDrawsFrame`, and AppTitleBar's Windows shell (no buttons, a press on the bar sends nothing).
- The e2e title bar test, which gains a Windows step: no buttons, and no window command from a click, double click or a press on the sidebar's top. It passes in Chromium and WebKit, and the functional suite passes in full (725, plus 75 timed and WebKit).
