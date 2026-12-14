# Test report: ATM-1038, choosing a machine's projects

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, the page playing the atm app (the e2e
fixture's `asApp`). The fixture answered the app's commands: `list_machines` with three machines, `machine_projects`
with each machine's workspaces and projects, `add_remote_projects` with how many were added, and `add_machine` with a
machine added. The e2e spec `machine-projects.spec.ts` and the component tests `MachineProjects.component.test.ts`,
`AddMachineDialog.component.test.ts` and `WorkspaceAddProject.component.test.ts` check the same steps; the rules (what
is added for what is picked, the button's words, the hint) are unit-tested in `machine-projects.test.ts`.

## Results

| Check | Result |
|---|---|
| A workspace's *Add project…* has *Another machine* in the app: *From another machine…*, and the machines added before | ✅ |
| The browser's *Add project…* has no other machine | ✅ |
| A machine added before opens straight on choosing its projects, titled *Add projects from build-box to default* | ✅ |
| *From another machine…* opens the Add machine dialog, which goes on to choosing the projects once the machine is added (*Choose its projects*), under the name given | ✅ |
| Each project with its key, name and folder there; one in this workspace already checked and disabled, *already in default*; one whose folder is gone says so | ✅ |
| *All projects on build-box, now and later* checks every project with it and adds the workspace whole | ✅ |
| A machine with several workspaces: grouped by them, *All* per workspace; one listed whole here checked and disabled | ✅ |
| The button says what it adds: *Add 1 project*, *Add all of default*, *Add all of Empty and 1 project*; disabled with nothing picked | ✅ |
| The hint always ends the list, *Don’t see your project? Run atm db migrate once in its folder on build-box.*, its ⓘ saying why (opening upward, inside the dialog) | ✅ |
| A machine with no projects: the hint and why in full, in place of the list | ✅ |
| A machine that can't be read says why, with *Try again*; an addition refused says why and stays | ✅ |
| Added: the workspaces reload and the dialog closes | ✅ |
| Readable in the dark and the light theme | ✅ |

## Screenshots

*Add project…* with *Another machine*:

![Add project, dark](01-add-project-dark.png)
![Add project, light](01-add-project-light.png)

A machine's projects, one picked:

![One workspace, dark](02-one-workspace-dark.png)
![One workspace, light](02-one-workspace-light.png)

Why a project may be missing:

![Why, dark](03-why-dark.png)
![Why, light](03-why-light.png)

A machine with several workspaces, one added whole:

![Several workspaces, dark](04-several-workspaces-dark.png)
![Several workspaces, light](04-several-workspaces-light.png)

A machine with no projects:

![No projects, dark](05-no-projects-dark.png)
![No projects, light](05-no-projects-light.png)

A new machine, added from *From another machine…*, then its projects:

![Added, next its projects](06-added-next-dark.png)
![Then its projects](07-then-projects-dark.png)

## Found and fixed while testing

- The machines under *Add project…*, like the projects atm knows above them, were in the page's base size, larger
  than the rest of the popover: now its small text.
- The why's tooltip was cut off by the dialog: only the list scrolls now, and the tooltip opens upward.
