+++
id = "01a21f46-f35c-736b-8921-ee1d1b41e503"
number = 185
title = "ADR-010: CompMD packs from a registry at runtime"
status = "approved"
tasks = ["ATM-783"]
author = "claude:1638838a"
reviewers = []
created = 2026-11-27T23:11:13Z
updated = 2026-11-28T23:33:50Z
+++

ADR-010 proposes that documents atm renders (task text, review comments, the document viewer) may import CompMD packs from an npm registry when they're viewed, replacing R4 and R5 of the rendering design.

Worth checking:
- **The decision's scope** (1–6): registry packs always strict; only atm fetches (`fetch: "host"`), never the page; releases kept in the state folder; a per-user off switch; remote data and images stay refused.
- **The new wording of R4 and R5**, at the end of the Decision.
- **The threats table**: whether you accept the two that remain (npm's per-version download counts as a "was opened" signal; a spinning frame in WebKit).
- **The app's path** (3): its page is on Tauri's origin, so it reaches atm through a `Registry` over the app's scheme until CompMD's Tauri plugin has a registry route (CMD:IN-5).
- **The alternative of user-installed packs**, kept as a possible later policy ("off / listed / any"), not the default.
- **The implementation list** (7 tasks, not created yet): I'll create them once you approve.
