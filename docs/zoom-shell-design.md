# The zoom shell: crumbs that zoom, in place of the sidebar

**Status:** step 1 built (§7), from a session with Hakan (2026-12-28). An experiment: built behind a switch, in the
app only, beside today's shell. Step 1 and steps 2 to 4, with the open items of §8, are tasks of the sprint
*simpler UI-round2* (ATM-1408 to ATM-1423).

Builds on [the tabs design](tabs-and-navigation-design.md) (every page has an address) and
[the UI simplification](ui-simplification-design.md). With the switch on it replaces, in the app, the sidebar of
[the sidebar overhaul](sidebar-overhaul-design.md) and [the tab-focused layout](tab-focused-layout-design.md). The
clickable prototype the decisions were made on is Hakan's own:
[atm navigation: five shells, every view](https://claude.ai/artifact/VhjiywwGvY4sWzm11X1Qjs) (the *Combined* board).

## 1. In short

- **The problem.** The sidebar is not intuitive, and on a code review it is the fourth column beside the file tree,
  the diff and the threads. In a 1440 px window the diff gets 580 px with the sidebar open (240 px) and 776 px with
  it as a rail (44 px), the tree at 280 px and the threads at 340 px.
- **One bar replaces the sidebar and the view tabs.** A slim bar right under the title bar holds the crumbs of where
  you are: `atm › Solo SWE › sidedb › Kanban › CR-41`. The title bar keeps its title and the page's own parts (it was
  too full to take the crumbs too; ATM-1408). The diff gets 820 px in the same window.
- **A crumb is a zoom level.** A click on a crumb shows that level as a page: every workspace, a workspace's
  projects, a project's views, the view. There are no dropdowns and no Zoom out button; Backspace goes up one level.
- **Three things on top**, each a later step: a floating project switcher with number shortcuts, pins for the one
  or two items you come back to, and a queue mode that walks through what needs you.
- **The web UI does not change.** The shell is the app's, behind a feature switch that is off unless turned on.

## 2. The levels

| Level | Its page | Its crumb | Built from |
|---|---|---|---|
| Workspaces | every workspace as a region, with its projects and what needs you; *New workspace* | the app mark, when there are several workspaces | the Workspaces screen (`WorkspacesPage`) |
| Workspace | its projects as cards, *All projects* first; *Add a project*; *Edit workspace* | the workspace's name, when there are several workspaces; the app mark when there is one | All Projects' Overview (`ProjectsOverview`), the workspace editor |
| Project | its views as tiles, each saying what is in it (8 tasks, 1 review waiting for you); the current view outlined | the project's name, or *All projects* | new |
| View | the view, as today (Kanban, Task List, Dependencies, Overview, Inbox, Code Reviews, Documents, Timeline, Progress, Agents) | the view's name | today's pages, unchanged |
| Item | a task, a review or a document, as today | its key or title; not a link, it is where you are | today's pages, unchanged |

- **A click on a crumb goes to that level's page.** The view's crumb, from an item, is the way back to the view.
- **The app mark is the top.** It opens the highest level that holds a choice: the Workspaces page with several
  workspaces, the workspace's page with one.
- **Every level has an address**, so Back, Forward, a reload and a link all work as on any page: a project's level is
  `/projects/<id>`, All projects' `/all`, the workspace's `/projects`, Workspaces `/workspaces` (each also under
  `/w/<workspace>`; `docs/multi-project-api.md` §2.7).
- **The view tabs are not shown** under the switch: the project level is where a view is chosen. Changing view is two
  clicks (the project's crumb, the view's tile) where a tab took one; §8 keeps that open.
- **All projects** is a project-level scope as today, with its seven views and no Inbox or Documents.

## 3. A level joins the crumbs only once it holds a choice

| What the user has | The bar | The app mark opens |
|---|---|---|
| No project | the app mark | the workspace's page: *Add your first project* |
| One project, one workspace | `atm › project › Kanban` | the workspace's page |
| Several projects, one workspace | the same | the workspace's page |
| Several workspaces | `atm › workspace › project › Kanban` | the Workspaces page |

- **Adding the first project opens its Kanban at once.** Later ones are added from the *Add a project* card on the
  workspace's page.
- **A new user never sees a workspace crumb**, and nothing of steps 2 to 4 until it has something to show: no
  switcher under two projects, no queue button with nothing waiting.

## 4. Where a workspace is edited

On the workspace's page: *Edit workspace* in its header opens the editor in place (name, look, its projects, their
order, remove), built from today's `WorkspaceEditor`, `WorkspaceLookPicker` and `WorkspaceAddProject`. *New workspace*
is on that header while there is one workspace, and on the Workspaces page once there are several. The projects' order
there is the order the switcher numbers them (§5).

## 5. Later steps

- **Step 2: the floating project switcher.** A pill over the page's bottom lists every project of the workspace,
  numbered, each with its count of what needs you: `0 All · 1 atm 3 · 2 sidedb 1 · 3 hstack`. A click, or the
  modifier and the number, goes to that project and keeps the view (Kanban to Kanban). It is a preference of the zoom
  shell, on or off, and shows only on a level's page or a view: never on an item's page (a task, a review, a
  document), where switching makes no sense (CR-651), nor on Settings, the workspace and Workspaces pages, under two
  projects or in the queue. It answers
  what recent projects in the bar did not: no arbitrary count, no width taken from the bar, every project at a
  glance.
- **Step 3: pins.** *Pin* shows on an item (a review, a task, a document) and puts it in the bar's right end; a click
  returns to it, in whichever project it is. Pins are today's pinned tabs that show an item. A project or a view is
  not pinned: the switcher and the levels reach those.
- **Step 4: queue mode.** *Needs you · 5* in the bar starts it: each waiting item opens in turn, with *Done, next*
  and *Skip* in a bar under the page. Leaving or finishing returns to the page it was started from. It reads what the
  Needs you menu reads, of the kinds its choice counts (`lib/needs-you-queue.ts`, ATM-1417): the workspace's projects
  in their order, and in each its code reviews waiting for you, then its tasks waiting on you, then its Inbox page
  while items are open. atm serves no time an item began waiting and nothing of documents to read, so it is neither
  oldest first nor has documents (Hakan, ATM-1417: built from what atm serves).

## 6. How it is built beside today's shell

- **A feature switch, `zoom_shell`**: one more of the customization's features
  (`crates/atm-common/src/customization.rs`), off unless turned on, as `frozen_tabs` is, and shown in Settings in the
  app only. A record that keeps a feature an older atm doesn't have reads without it, so turning it off, or running an
  older atm, shows today's shell with nothing lost.
- **In the app only.** The shell is shown when the page runs in the app's layout and the switch is on:
  `dashboard.zoomShell` (`dashboard.withSidebar` and the feature). The browser's dashboard never shows it and its code
  paths are not touched.
- **One place decides.** `App.svelte` leaves the sidebar out under `dashboard.zoomShell` and shows a level's page
  (`WorkspaceLevel`, `ProjectLevel`) where the address names one. `AppTitleBar.svelte`, on every kind of page, puts
  the crumb bar (`CrumbBar`) in a bar of its own under itself, pinned there; its height and the title bar's are
  tokens (`--titlebar-height`, `--crumb-bar-height`), which what is pinned under them adds up. `ViewPanel.svelte` and
  `ProjectsOverview.svelte` leave their view tabs out under it.
- **Addresses from one table.** `lib/address.ts` reads and writes every page's address through a table of the
  SvelteKit routes (typed against `$app/types`' route IDs), `placeOf` and `placeAddress` turning an address into a
  place (a workspace, a scope, a view, an item) and back; the crumbs and the levels are built on places.
- **New code in a folder of its own**, `dashboard/src/lib/shell/zoom/`, with the crumbs' rule (`lib/crumbs.ts`: an
  address's crumbs, and the level above, which Backspace goes to) and the level pages' tiles (`lib/level-tiles.ts`)
  beside the other logic modules, unit-tested without a DOM.
- **Nothing new is stored in step 1.** The crumbs come from the address and the lists the dashboard already has
  (workspaces, projects). The app's tabs keep working underneath: a crumb's click navigates the current tab.
- **Tests.** The existing e2e specs and screenshots run with the switch off and stay as they are. The zoom shell's
  specs turn it on.

## 7. Step 1: built in the sprint *simpler UI-round2*

The crumb bar and the level pages, behind the switch, usable daily in place of the sidebar:

1. the `zoom_shell` feature and its switch in the app's Settings, under Features ▸ Layout (ATM-1390);
2. the crumbs' rule: an address and what the user has, to the crumbs shown (§2, §3; ATM-1391, with the route table);
3. the crumb bar in place of the sidebar, on every kind of page (ATM-1392), moved out of the title bar into a bar of
   its own under it (ATM-1408);
4. the project level's page and its address, All projects' at `/all` (ATM-1393);
5. the workspace's page (cards, *Add a project*, *Edit workspace*) and the Workspaces page as levels, with the app
   mark (ATM-1394);
6. the view tabs left out under the switch (ATM-1395);
7. the first-run states (§3; ATM-1396);
8. Backspace, one level up (ATM-1397);
9. the zoom shell's e2e specs (ATM-1398).

## 8. Open

- **Open tabs.** Under the switch the sidebar's Open section is a menu at the sub-title bar's right end: a click shows
  a tab, × closes it, and View ▸ Show Sidebar's key opens it (ATM-1423).
- **Two clicks to change view.** A chevron beside the view's crumb now lists the project's shown views (ATM-1419);
  the crumb's own click still goes to the view.
- **The switcher's place and its modifier.** Bottom center covers about 45 px of a page's last rows: its grip drags
  it along the bottom, and its chevron docks it into the sub-title bar's right end, the place kept per window
  (ATM-1420). The modifier with a number must not be one the app already uses.
- **The zoom itself.** Going down a level the page grows out of the tile or card clicked, going up (a crumb,
  Backspace) it shrinks back, through the View Transitions API where the webview has it; none with motion reduced
  (ATM-1421).
- **The review page's file tree** as a folding part of the crumbs (`… › CR-41 › sidedb.rs`), which would give the
  diff 1,100 px: the file in view is a crumb after the review's, unfolding the files from the bar (ATM-1422), so
  the page's own tree can stay closed.
