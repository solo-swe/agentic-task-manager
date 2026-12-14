+++
id = "01a2756e-3b26-71ef-b81b-9a6fd98e6bf7"
number = 398
title = "Views across projects include remote ones"
status = "approved"
tasks = ["ATM-1041"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T16:41:28Z
updated = 2026-12-14T17:07:47Z
+++

The views across projects (Overview, Omniboard, Task List, Agents, Progress, Timeline, search) now include the workspace's remote projects, and leave out those on a machine that isn't connected, with a line saying so (design §5.4).

What to check:
- `remote-projects.ts`: `absentMachines` (which connection states leave a machine out, and why it says), `presentProjects`, `absentLine`, `returnedMachines`.
- `remote-views.ts`: search and All projects' timeline also ask each remote project's machine workspace (`api/v2/workspaces/<w>/search`, `…/timeline`) through `askMachine`; answers kept only for the projects listed here, under their page IDs; a machine that fails adds nothing.
- `state.svelte.ts`: `absent` and `present`; project sources skip absent machines; `machinesChanged` reloads (as a poll) when a machine comes back, on the overview. Testing found a page loaded while the machine was offline never showed its projects again; this fixes it.
- The test report with screenshots: `docs/test-reports/ATM-1041/report.md`.

Checks: unit 1982, integration and checks 1715, svelte-check and ESLint clean, remote-projects e2e 9 of 9. The full functional e2e suite passes. Only the screenshot tests fail when run on the host outside the Docker baseline container, about 63 px each, on screens this change doesn't touch.
