+++
id = "01a27134-11e3-71b7-8d7c-973d4420c644"
number = 372
title = "Windows 11 spike: results and two decisions"
status = "changes_requested"
tasks = ["ATM-519"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T20:59:27Z
updated = 2026-12-13T21:18:48Z
+++

Round 3: the Windows title bar decision changed (Hakan, 2026-12-13). Windows keeps the system's title bar, with the page's menus and tabs under it, so snap layouts on hovering maximize come from the system. This was the fallback §2 already named. The page draws no window buttons there.

- `docs/app-desktop-ui-design.md` §2: the decision paragraph now says this, and the "On Windows and Linux" paragraph points to it.
- ATM-1026 was added to build it. The menu's shortcuts are still ATM-1024's, because the native menu stays hidden.
