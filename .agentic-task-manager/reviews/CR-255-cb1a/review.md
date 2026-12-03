+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "open"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-03T00:53:17Z
+++

Round 5: c9, c10, and the project-focused workspace switch reported in chat.

## What changed
- **c9, a project added to the first workspace too:** setting up a project in a folder that had none (`set_up_folder`, the app's Add project ▸ a folder) added it to `default` as well as to the workspace chosen. It now joins that workspace only (`crates/atm-lib/src/workspaces.rs`; the app command's doc; design §5.1). `atm db init` on the command line still adds to `default`. Adding a folder that already has a project, or a known project, never touched `default`.
- **c10, the switcher at the top right:** the app's title bar no longer has the workspace switcher, in either layout (`Header.svelte`). Tab-focused, the sidebar's icons switch; project-focused, the Workspaces menu. The webapp keeps its switcher next to the project chooser. Design §7 says so.
- **The project-focused switch:**
  - A switch carried the page shown into the other workspace (`/w/work/projects/<a default project>/…`): a project that workspace doesn't list, so the ID as its name, then the old workspace's data. It now opens the page that workspace last showed in this window, else its landing page (`openWorkspace`, also the webapp's).
  - While the new list loaded, the page had no projects ("no projects yet"). In the app it now starts from the workspace's list as last kept (`showKnownProjects`).
  - The strip's tabs of another workspace were named from the shown workspace's projects, so by their IDs. They are now named from their own workspace's kept list (`dashboard.projectIn`, `AppTitleBar.svelte`).

## Tests
- atm-lib: a folder set up joins the workspace only, not `default`.
- Unit: the title bar has no switcher in either layout (`AppLayouts`); a switch back opens the page each workspace showed last (`state.test.ts`).
- e2e: project-focused, a switch to another workspace opens its landing page, the other workspace's tab keeps its project's name, and switching back shows the board again. It failed before the fix (the tab named by the project's ID). The tab-focused switch test now uses the sidebar's switcher.
- Checks: the check, the unit tests (2679), cargo fmt and clippy, atm-lib's and the app's workspace tests, and the full functional e2e.
