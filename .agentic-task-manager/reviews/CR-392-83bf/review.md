+++
id = "01a27427-54c1-73f1-97ca-2eb8db3483bf"
number = 392
title = "Choosing a machine's projects for a workspace"
status = "approved"
tasks = ["ATM-1038"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T10:44:24Z
updated = 2026-12-14T16:12:08Z
+++

Choosing a machine's projects for a workspace ([remote projects](docs/remote-projects-design.md) §3.1, §3.4), in the app only. The test report, with screenshots of each case in both themes: [docs/test-reports/ATM-1038/report.md](docs/test-reports/ATM-1038/report.md).

## What to check

- **Where it starts.** A workspace's *Add project…* gets *Another machine*:
  - *From another machine…* opens the Add machine dialog for that workspace. Once the machine is added, the dialog goes on to its projects; its *Done* reads *Choose its projects*.
  - The machines added before are listed under it, each opening the dialog straight on its projects.
  - `machines/target.svelte.ts` holds what the dialog was opened for. The Workspaces screen's *Add a machine* opens it for a machine only, as before.
- **The picker**, `machines/MachineProjects.svelte`, with its rules in `machine-projects.ts`:
  - The machine's workspaces, each with its projects (`machine_projects`). A project already in this workspace is checked and disabled; one whose folder is gone says so.
  - *All … now and later* per workspace adds it whole (`add_remote_projects` with no projects). The button says what it adds.
  - The additions run one after another; then the workspaces reload and the dialog closes.
- **The hint, always shown** (CR-382): *Don't see your project? Run atm db migrate once in its folder on build-box.*, with an ⓘ saying why. With no projects, the why is shown in full in place of the list, as no tooltip fits that short dialog. The README and Help say it in the same words.
- **Tests:**
  - `machine-projects.test.ts`, `machine-dialog-target.test.ts` and `api-machines.test.ts`;
  - the component tests of `MachineProjects`, `AddMachineDialog` (both new paths) and `WorkspaceAddProject`;
  - the e2e spec `machine-projects.spec.ts`, with `list_machines`, `machine_projects` and `add_remote_projects` faked in `helpers.ts`.

## Decisions to look at

- **All is a checkbox per workspace there**, not the design's one radio: a machine may have several workspaces. With one, it reads *All projects on build-box, now and later*. The design doc's §3.4 records this as built.
- **The why's tooltip opens upward** in this dialog, as it sits at the dialog's foot and the dialog clips it otherwise. Only the list scrolls.
- **The list of projects atm knows** in *Add project…* now uses the popover's small text, like the machines under it. It was in the page's base size, larger than the rest.

## Checks

- svelte-check and ESLint: clean.
- Prettier: clean on the dashboard. `tests/scripts/serve.test.mjs` is flagged, unchanged since ATM-1046, and not touched here.
- Dashboard tests:
  - unit: 1825 passed, coverage floor kept;
  - integration: 760 passed;
  - checks: 915 passed.
- e2e:
  - 736 functional tests passed, and 75 WebKit and timed;
  - the 67 screenshot tests fail on this host, as they do off Docker. None of their pages show what changed here.
- No Rust change: the app's commands were already there.
