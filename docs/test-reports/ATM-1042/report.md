# Test report: ATM-1042, the Workspaces screen's machines

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, the page playing the atm app (the e2e
fixture's `asApp`). The fixture answered the app's commands as the app and atm on the other machine would:
`list_machines` with two machines (Build box, whose ATM and LAB the default workspace lists, and home-server, which no
workspace uses) and the workspaces using them (`uses`), `subscribe_machine` with each one's connection (home-server
reconnecting), `retry_machine` connecting again, `remote_request` with atm's whoami on the machine (its version and
platform), `rename_machine` and `remove_machine`. The e2e spec `machines.spec.ts` checks the same steps; the words of
the screen are unit-tested (`machine-uses.test.ts`), its store (`machine-list.test.ts`), the commands as the page calls
them (`api-machines.test.ts`), its address (`address.test.ts`), and the screen in `WorkspacesPage.component.test.ts`.
atm-lib's `Machines::uses`, the app's `list_machines` and atm-api's whoami (its platform) have their own tests.

## Results

| Check | Result |
|---|---|
| The machines under the workspaces, each with its route and its connection's state, its mark colored by it | ✅ |
| Each machine watched while the screen shows, its row following the state the app tells | ✅ |
| A machine opens at its address (`/workspaces?machine=box`), in place of a workspace | ✅ |
| Connected: *SSH · me@build-box.lan · atm 0.50.0 · Linux arm64*, what atm there says asked once through its connection | ✅ |
| Away: the state's words (*home-server offline · retrying in 30 s*), and nothing asked of it | ✅ |
| *In workspaces*: each workspace listing its projects, and which (*default: ATM, LAB*); one no workspace uses says how to add its projects | ✅ |
| *Reconnect*: `retry_machine`, then the new connection watched (connected, and atm's version and platform shown) | ✅ |
| *Rename* in place: Enter saves, Escape leaves it; the list and the projects' marks follow | ✅ |
| *Remove machine*: at once, with no question (design §4); the screen says what it did, its projects leave the sidebar | ✅ |
| A removal refused says why, and the machine stays | ✅ (component test) |
| A machine that isn't listed says so | ✅ (component test) |
| The web app has no machines | ✅ |
| Its pinned host key forgotten on removal | ❌ not done: corridor 0.4 has no way to forget one (see the review) |

## Screenshots

The machines under the workspaces, each with its route and state:

![Machines](01-machines-list.png)

Build box, connected: what atm there says, and the workspaces using it:

![Connected](02-machine-connected.png)

home-server, away and used by no workspace:

![Offline](03-machine-offline-unused.png)

After *Reconnect*:

![After reconnect](04-after-reconnect.png)

Renaming in place:

![Renaming](05-renaming.png)

*Remove machine*, hovered (its title, a native tooltip not in the screenshot, says it removes the machine and its
projects at once, and that nothing on the machine changes):

![Remove](06-remove-title.png)

Removed: what it did, its projects gone from the sidebar:

![Removed](07-removed.png)
