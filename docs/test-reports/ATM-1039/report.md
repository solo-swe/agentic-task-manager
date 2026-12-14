# Test report: ATM-1039, remote projects in the shell

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, the page playing the atm app (the e2e
fixture's `asApp`). The fixture answered the app's commands as the app and atm on the other machine would:
`list_projects` with the workspace's remote entries (Build box's `atm`, and `gone`, which Build box no longer lists),
`remote_request` with atm's answers on Build box (its workspace's projects, a project's tasks, timeline, claims and
worktrees), `subscribe_machine` with the machine's connection (and each change the test told), `retry_machine`
connecting again, and `subscribe_remote`. The e2e spec `remote-projects.spec.ts` checks the same steps; the routing of
a remote project's requests, the listing, the states and the menu item are unit-tested (`api-remote.test.ts`,
`remote-projects.test.ts`, `machine-link.test.ts`, `machine-links.test.ts`, `api-machines.test.ts`, `changes.test.ts`,
`http.test.ts`, `state.test.ts`, `places.test.ts`, `project-menu.test.ts`), and the banner in
`RemoteStatus.component.test.ts`. atm-lib's `Machines::retry` and the app's `retry_machine` have their own tests.

## Results

| Check | Result |
|---|---|
| The workspace's remote projects listed after its own, in the sidebar and as cards, marked with their machine (*ATM @ Build box*) | ✅ |
| Only the projects the workspace names (Build box's other project left out); one Build box no longer lists shows as missing | ✅ |
| A remote project's page read through `remote_request`, on the machine's own workspace routes (`api/v2/workspaces/work/projects/atm/…`) | ✅ |
| Its own name marked too, in the title bar, the tab and the window title (*Standard Project @ Build box - Tasks*); a long name is cut before the mark, never the mark | ✅ |
| Connected: nothing over the page | ✅ |
| Connecting: a quiet line, *Connecting to Build box…* | ✅ |
| A tailnet's approval: the banner with *Open approval page* | ✅ |
| Away: *Build box offline · retrying in 10 s*, *Showing what it last answered, at 11:03 AM, read-only.*, *Retry now*; the page under it dimmed, its last answer kept | ✅ |
| Stopped (atm not running there): what to do, in atm's words, and *Retry* | ✅ |
| *Retry now*: `retry_machine`, the watch again, the banner gone and the page back to full strength | ✅ |
| Right-click on a remote project: *Open in New Tab*, *Copy Link*, *Copy path on Build box* (copies `/home/me/atm`); no workspace changes | ✅ |
| The all-projects strip draws the projects that answered: one that can't be read is left out rather than failing the strip | ✅ |
| After a restart, the list kept (with its remote entries) still lists them when atm's answer is unchanged | ✅ |

## Screenshots

The sidebar and All Projects' Overview, the remote projects marked with their machine, the one Build box no longer
lists shown as missing:

![Sidebar and overview](09-overview-cards.png)

A remote project's board, connected:

![Connected](02-remote-board-connected.png)

Connecting, a quiet line:

![Connecting](03-connecting.png)

Waiting on a tailnet's approval:

![Approval](04-awaiting-approval.png)

The machine away: what happened, the last answer read-only and dimmed, *Retry now*:

![Offline](05-offline-dimmed.png)

atm not running there: what to do, *Retry*:

![Stopped](06-stopped-endpoint.png)

After *Retry now*:

![After retry](07-after-retry.png)

Its right-click, *Copy path on Build box*:

![Copy path](08-copy-path-menu.png)

The first load, before the projects' own names were read (the workspace's names, marked):

![First load](01-sidebar-and-overview.png)
