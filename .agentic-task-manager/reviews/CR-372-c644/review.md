+++
id = "01a27134-11e3-71b7-8d7c-973d4420c644"
number = 372
title = "Windows 11 spike: results and two decisions"
status = "open"
tasks = ["ATM-519"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T20:59:27Z
updated = 2026-12-13T20:59:27Z
+++

The Windows 11 spike, done in the VM with the installed app. Results are in the design doc's §2 and §6, and the [test report](docs/test-reports/ATM-519/report.md) has screenshots of every check.

**Works:** resizing from every edge, Alt+Space, dragging by the title bar, double-click to maximize and restore. In the smoke test, the project opens, printing works and Check for Updates answers. The installer and `atm` on PATH are covered by CR-370's report.

**Two decisions for you:**

1. **Snap layouts on hovering the maximize button don't appear.** Windows shows them only over what its hit test calls a maximize button. The page's button would need the window subclassed to answer `WM_NCHITTEST` with `HTMAXBUTTON` over it, which is a hack by the design's measure. The design's fallback is the system's title bar on Windows. Win+Z still shows the layouts. Keep the page's bar without hover snap, take the fallback, or try the hit-test hack?
2. **The menu's accelerators don't fire while the native menu is hidden.** WebView2 has the keyboard. The design's decided fallback is for the page to handle the menu's keys from its definition. Shall I add that as a task?

Also seen: at first launch the window was taller than the VM's screen, with the status bar under the taskbar until resized. I couldn't tell whether that's the default size at this scaling or a saved size, so it's noted in the report rather than filed.
