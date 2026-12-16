+++
id = "01a27c29-c90f-7797-b3cb-ab4fe1b1eaca"
number = 424
title = "Remote projects reorder within their machine, under a header per machine"
status = "approved"
tasks = ["ATM-1092"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T00:04:02Z
updated = 2026-12-16T01:01:18Z
+++

Round 2 (4acb368), as asked in the conversation: icons for machines (Set A) and a subtle header.

- **The machine's system is kept.** Corridor's host information says the system a machine runs once connected; atm keeps it on the machine as `os` (`linux`, `macos`, `windows`; anything else reads as none and is written back as it was). It is saved each time the connection reaches Connected (`Machines::watch_link`), so the icon stays while the machine is away. It goes to the page with the workspace's remote entries (`machine_os`).
- **The header** shows the system's icon and the machine's name, small and muted: no uppercase, no bold, no rule, a little space above. macOS `apple`, Windows `grid-2x2`, Linux `square-terminal`, and `server` until the machine has said. On the rail, the icon alone at the same height.
- **The icon picker** (workspace icons in Settings, the one icon list users pick from) gains `square-terminal`, `laptop`, `laptop-minimal`, `monitor`, `computer` and `grid-2x2`; `apple` and `server` were there. atm's list (`workspace-icons.json`) and the page's are kept equal by their tests.

To check: the header's look in the app with a real machine (none here, so no screenshot yet), and that `os` on the machine record is fine as a display hint only (nothing decides by it).
