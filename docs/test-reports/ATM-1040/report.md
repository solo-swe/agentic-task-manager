# ATM-1040: addresses for remote projects, a test report

The dashboard's build was tested through the e2e fixture, which plays the atm app's machine commands and atm on the
machine: the workspace lists `ATM` of *Build box*'s (`box`) workspace `work`, and the app lists the one machine
`box`. It was tested on Linux in Chromium at 1280×800, on 2026-12-14. The screenshots were taken by a temporary spec,
deleted since.

| # | Step | Expected | Result |
|---|---|---|---|
| 1 | Open `/projects/atm%40box/kanban` | the remote project's board, read through its machine; the address written with a readable `@` | the board shows; the address is `/projects/atm@box/kanban?sprint=active` ([01](01-remote-board.png)) |
| 2 | Open its first card | in the app's tabs, the task's own page, under the same project | `/projects/atm@box/tasks/T-001` ([02](02-remote-task-page.png)) |
| 3 | Open `/projects/atm@home/kanban` (`home` isn't a machine the app lists) | *No machine “home”*, with *Add a machine…* | as expected ([03](03-unknown-machine.png)) |
| 4 | Click *Add a machine…* | the Add machine dialog | it opens ([04](04-add-machine-from-link.png)) |
| 5 | Open `/projects/other@box` (on Build box, but not in this workspace) | *No project “other” on Build box*, by the machine's name, with *Configure Workspaces…* | as expected ([05](05-not-in-workspace.png)); *Configure Workspaces…* opens the Workspaces screen (e2e) |
| 6 | In the browser, not the app, open `/projects/atm@box` | that projects on other machines open in the app; no machine asked | *“atm” is on box* ([06](06-in-browser.png)) |

## Also checked
- **atm serve** (atm-api's `pages.rs`) serves the page at `/projects/<id>@<machine>/…`, on every project page: a tab, a review, a task, a document. It refuses `@` in any other form: nothing before it, a machine ID atm doesn't take (`-box`, `b_x`, more than 32 characters), or two of them.
- **The app's `atm://` links**, which `open_window` and the saved tabs are also checked by, take the same form, in `/w/<w>/projects/…` too. Before this task they refused any `@`, so a remote project's page couldn't open in a new window or come back with its tab. An `@` anywhere else in the path is refused.
- **The page's `PAGE_PATH`** and the e2e server's copy of it take the same form.

## Screenshots
![The remote board](01-remote-board.png)
![A remote task's page](02-remote-task-page.png)
![No machine](03-unknown-machine.png)
![Add a machine from the link](04-add-machine-from-link.png)
![Not in this workspace](05-not-in-workspace.png)
![In the browser](06-in-browser.png)
