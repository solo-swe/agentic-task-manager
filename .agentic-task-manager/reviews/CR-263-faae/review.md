+++
id = "01a23b3a-9ba9-743d-ba5f-86676837faae"
number = 263
title = "First-run design: a welcome and a guided tour"
status = "approved"
tasks = ["ATM-882"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:27:06Z
updated = 2026-12-03T10:00:45Z
+++

The first-run design, for your review before it is split into tasks (§6).

The choices to look at:
- **The welcome** (§1) in place of *No projects yet*: add a project, connect your agents, pick a layout (app), each marked done once it is.
- **The tour is offered, not forced** (§2): a corner card; six steps pointing at the real controls, one path per layout and one for the browser; skippable, resumable from Help, and new versions offer only their new steps.
- **Users from before** this version aren't offered it; What's new says where it is (§1, §3).
- **Kept in the prefs** per app and browser, nothing on the server (§3).
- **No library** (§5): Bits UI's popover, anchored to the control.
