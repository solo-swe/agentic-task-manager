+++
id = "01a29294-b0ae-76c0-98dc-eca77fe87f68"
number = 503
title = "Frozen tabs behind a setting, off by default"
status = "approved"
tasks = ["ATM-1153"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:32:27Z
updated = 2026-12-20T08:33:33Z
+++

Frozen tabs is now a feature in Settings ▸ Features, under a new **Tabs** group, and it is off by default (`frozen_tabs`, in both `FEATURES` lists, TypeScript and Rust).

When it is off:
- tabs show no snowflake (`Sidebar.svelte`);
- the tab menu has no Freeze or Unfreeze item (`AppContextMenu.svelte`: `freezeTab` is undefined, and the menu leaves out an item it has no action for);
- every tab is live: `+layout.svelte` skips the frozen-tab rule;
- `frozenTabs` in prefs is left as it is, so turning the feature back on freezes those tabs again.

**Projects rows are not affected.** Their own rule (a step out of a project's tabs opens a new tab) is checked first and does not depend on the feature. A comment in `+layout.svelte` now says so.

What to check:
- The new e2e spec turns Frozen tabs off with the board frozen earlier. It checks that the snowflake and Freeze are gone and that a review link opens in place. It also checks that the project's row still keeps its own pages, while a task page opens in a new tab.
- The existing frozen-tab spec still passes: the e2e fixture turns every feature on.
- Component tests cover the Features row (off by default; switched on, it is saved) and the sidebar (no snowflake when off; turned back on, a tab frozen earlier shows frozen).
- Existing users with features they saved earlier: a feature their record doesn't name reads as off, so Frozen tabs is off for them too until they turn it on.
