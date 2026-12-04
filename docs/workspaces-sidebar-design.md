# Workspaces in the app (ATM-792)

**Status:** draft, designed with Hakan (inbox IN-11). The choices in §1 are his, made in the session on 2026-12-02.
§9 lists what round 1 decided; §10 the tasks it would become.

Builds on [ADR-003](adr/ADR-003-workspaces.md) (workspaces as atm has them: named lists of projects in the state
folder, `default` always there), the [tab-focused layout](tab-focused-layout-design.md) (ATM-790: the sidebar of
New Tab, Pinned and Open) and the [sidebar overhaul](sidebar-overhaul-design.md) (ATM-728, which kept workspaces out
of the UI: "no new workspace UI", CR-135; IN-11 now asks for one).

## 1. In short (decided with Hakan)

- **A workspace is a space, as in Arc.** In the tab-focused layout each workspace has **its own Pinned and Open tabs**
  and its own New Tab scope. Switching swaps the sidebar's tabs in the same window (§3).
- **The switcher is a row of icons at the bottom of the sidebar:** one per workspace, its emoji or initial in its
  color, the current one filled. `+` opens the Workspaces screen on a new workspace (§4, §5.1.1).
- **Projects are added and removed in three places** (§5):
  - the **Workspaces screen**: every workspace, the active one chosen there, and the selected one's name, icon, color
    and projects with *Add project…* and Remove. Every layout opens it, the webapp too: *Configure Workspaces…* at the
    end of the project chooser (Hakan, CR-242);
  - **New Tab's chooser**: an *Add project…* row at the end of its projects;
  - **right-clicking a project** wherever one is listed: *Add to workspace ▸*, *Move to workspace ▸*, *Remove from
    this workspace…*.
- **A Workspaces menu** in the app's menu bar, in both layouts: switch, new, the Workspaces screen (§6).
- **Project-focused works as the webapp does:** *Configure Workspaces…* in the project chooser, and the app's
  Workspaces menu to switch (the app's title bar has no switcher). Only tab-focused gets the sidebar's switcher (§7).
  Pinning is tab-focused's too: project-focused shows the same tabs with no pins (§7).

## 2. Today

| | Today |
|---|---|
| Creating, renaming, deleting a workspace | the CLI only (`atm workspace create/rename/delete`) |
| Adding and removing projects | the CLI (`atm workspace add-project/remove-project`); `atm db init` and `atm db migrate` add a project to `default` |
| Switching | `WorkspaceSelector.svelte` in the title bar, shown only with more than one workspace; the server or app records the last opened (`recent.json`) |
| The app | reads workspaces (`list_workspaces`, `subscribe_workspace`); writes none |
| Tabs | one list per window (`app-tabs.svelte.ts`), kept for pinned tabs (T-518) |

## 3. A workspace is a space

```wireframe {alt="The tab-focused app with the Work workspace: its own pinned and open tabs, and the switcher at the bottom of the sidebar"}
window "atm, tab-focused, workspace Work" device=desktop:
  row:
    col 260:
      panel id=sidebar:
        row:
          button "Hide" icon="panel-left"
          button "‹"
          button "›"
        button "New Tab" icon="plus" id=newtab
        section "Pinned":
          list:
            item "ATM - Tasks"
            item "CMD - Inbox"
            item "All - Code Reviews"
        separator
        section "Open":
          list:
            item "ATM - CR-240"
            item "ATM - remote-bridge-design.md"
        separator
        row id=switcher:
          button "💼" primary
          button "🏠"
          button "🧪"
          button "+"
        text "Work · 4 projects" muted size=small
    col fill:
      header:
        text "ATM - Tasks" bold
      tabs:
        tab "Board" active
        tab "List"
        tab "Dependencies"
      panel:
        text "The page, as today" muted
annotation "Work's own tabs: Home has others" target="sidebar" position=right
annotation "Click, or swipe sideways with two fingers on the sidebar" target="switcher" position=bottom
```

- **Each workspace keeps its own tabs:** Pinned (kept when the app quits) and Open (closed when it quits, as now). The
  app's kept-windows file (T-518) holds the pinned tabs per workspace, and remembers which tab was active in each.
  These are the tabs of both layouts (one list, [the layout design](tab-focused-layout-design.md) §7): project-focused
  draws them in its strip with no pins, its pinned ones as ordinary tabs, and keeps every tab when the app quits.
- **Switching** shows the other workspace's tabs and its active tab. It closes nothing: Work's open tabs are still
  there when you come back, until the app quits.
- **A window shows one workspace at a time, and switches freely.** ADR-003 §5 says "one window per workspace", which
  reads as if a window were tied to a workspace; it isn't, and a note in ADR-003 says so (Hakan, CR-242).
- **Several windows** (File ▸ New Window, Move Tab to New Window; T-511): each shows any workspace. **Pinned tabs
  belong to the workspace**, so two windows on one workspace show the same pins, and a pin in one appears in the
  other. **Open tabs belong to the window.**
- **New Tab, All projects and search** cover the current workspace's projects, as now.
- **A tab of a project not in the workspace** (a link followed from another workspace's project) opens in this
  workspace's tabs. Its row shows the project's own mark, and its right-click offers *Add ATM to Work*.
- **The address** carries the workspace as ADR-003 has it (`/w/<w>/…`), so a deep link opens in the workspace it
  names, switching if needed.

## 4. The switcher

- **One icon per workspace**, in the workspaces' order: its emoji, or its first letter on its color. The current one
  is filled, and its name and project count show under the row. Hovering one shows its name and its *waiting on you*
  count (reviews, questions), so another workspace's work isn't lost from view.
- **`+`** opens the Workspaces screen on a new workspace (§5.1.1): you name it, choose its look and add its projects
  there. It's the same form as the screen's *New workspace* and the menu's *New Workspace…*, so there is one way to
  make a workspace.
- **More than about 6** (whatever fits the sidebar's width): the rest go into a `⋯` menu at the row's end.
- **Switching:** a click, or a two-finger swipe sideways on the sidebar, as Arc does. No keyboard shortcuts yet
  (Hakan, CR-242): they can come later.
- **Right-click an icon:** *Edit workspace…* (the Workspaces screen, on it), *Move left / right*, *Delete workspace…* (not for `default`).
  *Delete workspace…* opens the screen on it with its deletion asked (`/workspaces?w=<w>&delete`), so there is one
  confirmation.
- **One workspace only** (most users): the row shows just that one and `+`, so it's discoverable without being in the
  way. The sidebar's hidden rail shows the current workspace's icon at its bottom.

### 4.1 What a workspace looks like: name, emoji, color

ADR-003's workspace file gains three optional fields, `name` (its name as shown), `icon` (one emoji) and `color`
(one of the project colors, ATM-795, by name: green, blue, purple, orange, pink, cyan, yellow, red). Without them, a
workspace shows its ID and initial on a neutral color, so CLI-made workspaces need nothing. The CLI sets them too:
`atm workspace edit <w> --name Work --icon 💼 --tint blue` (`--tint`, as atm's `--color` is the terminal's). The
workspaces' order is `workspaces/.order.json`, set by `atm workspace move <w> --before <other>`.

## 5. Adding and removing projects

### 5.1 The Workspaces screen

One page for every workspace (`/workspaces`, `?w=<id>` for the one selected), the same in the app's two layouts and
the webapp (Hakan, CR-242). It opens from:
- *Configure Workspaces…*, the last item of the project chooser, in a muted color after a separator (project-focused,
  the webapp; §5.4);
- the sidebar switcher's `+` and right-click (tab-focused);
- the Workspaces menu (the app).

```wireframe {alt="The Workspaces screen: every workspace on the left, the selected one's look and projects on the right"}
window "Workspaces" device=desktop:
  row:
    col 240:
      section "Workspaces":
        list id=spaces:
          item "💼 Work · 4 projects · active" chevron
          item "🏠 Home · 2 projects" chevron
          item "🧪 Experiments · 5 projects" chevron
        button "New workspace" icon="plus"
    col fill:
      header:
        row justify=between:
          text "💼 Work" bold size=large
          button "Make active" disabled id=active
      section "Look":
        row:
          input placeholder="Work" id=name
          combo "Icon" value="💼"
          combo "Color" value="Blue" options="Blue, Green, Orange, Purple, Red, Gray"
      section "Projects" badge="4":
        list:
          item "ATM · Agentic Task Manager · ~/workplace/agentic-task-manager"
          item "CMD · CompMD · ~/workplace/compmd"
          item "WEB · Website · ~/sites/web"
          item "OLD · Old prototype · ~/archive/proto · missing" id=missing
        row:
          button "Add project…" primary id=add
          button "Remove missing projects"
      section "Danger":
        button "Delete workspace…"
annotation "Drag to reorder; the order is the switcher's" target="spaces" position=bottom
annotation "Switches this window (or tab) to it; disabled for the active one" target="active" position=right
annotation "Each row: Remove on hover, and Show in Finder (the app)" target="missing" position=right
annotation "A known project, or a folder (the app only)" target="add" position=right
```

- **The active workspace** is the one this window (or browser tab) shows. *Make active* switches to it, as the
  switcher does; the server or app records it as the last opened, as now.
- **Add project…** offers two ways in, in one popover:
  - **a project atm knows** (in another workspace), listed with its logo, added with a click: the app and the
    webapp;
  - **a folder:** the system's folder picker, the app only (a browser can't hand a folder's path to a page). atm finds
    the project in that folder, or, for a folder without atm, **offers to set one up there** (`atm db init`'s work,
    after a confirmation that names the folder). Either way the project joins this workspace only, not `default` too
    as `atm db init` on the command line makes it.
- **Remove** takes the project out of this workspace only. Its folder and its tasks are untouched, which the
  confirmation says. Its tabs in this workspace close; Pinned ones ask first. Remove and Delete ask in place, in the
  project's card and under the workspace's head, not in a dialog over the page.
- **Remove missing projects** is `atm workspace prune`.
- **Delete workspace…** asks, says how many projects it lists (they stay in their other workspaces and on disk), and
  closes its tabs. `default` can't be deleted, only renamed in its display name.

#### 5.1.1 A new workspace

The switcher's `+`, the screen's *New workspace* and the menu's *New Workspace…* all open the screen with a new,
unsaved workspace selected (Hakan asked what `+` opens, CR-242):

```wireframe {alt="The Workspaces screen with a new, unsaved workspace: its name focused, a suggested icon and color, no projects yet"}
window "Workspaces, a new workspace" device=desktop:
  row:
    col 240:
      section "Workspaces":
        list:
          item "💼 Work · 4 projects · active" chevron
          item "🏠 Home · 2 projects" chevron
          item "New workspace · not saved" chevron id=draft
    col fill:
      header:
        text "New workspace" bold size=large
      section "Look":
        row:
          input placeholder="Name" id=newname
          combo "Icon" value="N"
          combo "Color" value="Green" options="Blue, Green, Orange, Purple, Red, Gray"
      section "Projects" badge="0":
        text "No projects yet" muted
        button "Add project…" id=newadd
      row:
        button "Cancel"
        button "Create" primary id=create
annotation "The name is focused; the icon is its initial until you pick an emoji, the color the first unused one" target="newname" position=right
annotation "Disabled until it has a name; creates it and makes it active in this window" target="create" position=top
```

- **Nothing is written until *Create*.** *Cancel*, or leaving the screen, drops the draft.
- **The name is required** and unique among the workspaces; the icon and the color are suggested and optional.
- **Projects are optional too:** a workspace may start empty and get its projects later. Those picked before *Create*
  are added with it.
- **After *Create*** the new workspace is active in this window, with an empty sidebar (tab-focused) or the
  All projects page, and the screen stays open on it.

### 5.2 New Tab's chooser

The chooser of scope and item (`/new`) lists the workspace's projects. Its last row is **Add project…**, the same
popover as §5.1, so a new project is added where you'd first look for it.

```wireframe {alt="New Tab's chooser with the Add project row at the end of the projects"}
window "New Tab" device=desktop:
  row:
    col 260:
      list:
        item "All projects" chevron
        item "ATM · Agentic Task Manager" chevron
        item "CMD · CompMD" chevron
        item "WEB · Website" chevron
        item "+ Add project…" id=addrow
    col fill:
      list:
        item "Tasks"
        item "Inbox"
        item "Code Reviews"
annotation "Opens the same popover as the Workspaces screen" target="addrow" position=right
```

### 5.3 Right-clicking a project

Wherever a project is listed (New Tab's chooser, All projects' cards and lists, a project tab's row in the sidebar):

- **Add to workspace ▸** the other workspaces, and *New workspace…*;
- **Move to workspace ▸** the same, removing it from this one;
- **Remove from Work…**, with the confirmation of §5.1: the screen opens on the workspace with that project's removal
  asked (`/workspaces?w=<w>&remove=<project>`).

These are the app's right-click menu (the browser keeps its own). *New workspace…* opens the screen's new workspace,
where its projects are picked. A change that is refused says why in the status bar. A project tab's right-click shows
them as a group of their own, after its tab items.

### 5.4 *Configure Workspaces…* in the project chooser

The project chooser (`ProjectSelector.svelte`, in the title bar of project-focused and the webapp) ends with a
separator and **Configure Workspaces…**, in a muted color with a gear icon, so it's there without competing with the
projects. It opens the Workspaces screen with the current workspace selected.

```wireframe {alt="The project chooser's menu, ending with a muted Configure Workspaces item"}
window "Project chooser" device=desktop:
  panel:
    list:
      item "All projects"
      item "ATM · Agentic Task Manager"
      item "CMD · CompMD"
      item "WEB · Website"
    separator
    text "⚙ Configure Workspaces…" muted id=configure
annotation "Opens the Workspaces screen (§5.1), the same in the app and the webapp" target="configure" position=right
```

## 6. The Workspaces menu (both layouts)

A new menu in the app's menu bar, between Go and Window:

- each workspace, the current one checked;
- Next Workspace / Previous Workspace;
- New Workspace… (§5.1.1);
- Configure Workspaces… (the screen, §5.1);
- Add Project to Workspace….

No keyboard shortcuts yet (Hakan, CR-242). The menu is built by the app from `list_workspaces`, as the Window menu is
from its windows.

## 7. The layouts and the webapp

| | Switcher | Workspaces menu | Adding and removing projects |
|---|---|---|---|
| **Tab-focused** | the icons at the sidebar's bottom (§4) | yes | the screen, New Tab, right-click |
| **Project-focused** | the Workspaces menu | yes | the screen (*Configure Workspaces…*), right-click on All projects |
| **Webapp** | the title bar's switcher, as now | — (no menu bar) | the screen (*Configure Workspaces…*): known projects only, no folders; right-click on All projects |

- **The app keeps tabs per workspace in either layout.** Project-focused, the strip shows the workspace's tabs, as the
  tab-focused sidebar does (§3), but with no pins (its pinned tabs as ordinary ones, roughly one per project), and
  switching shows the other's as the window left them; a workspace with none yet
  opens one at All projects' Overview, where + opens one in that layout. The webapp has no tabs: switching opens the
  page that workspace last showed there, else its landing page.
- **The webapp's title bar switcher** (`WorkspaceSelector.svelte`) gains the workspace's icon and color, for quick
  switching; configuring goes through the project chooser's *Configure Workspaces…*. The app's title bar has no
  switcher in either layout: the sidebar's icons and the Workspaces menu switch.

## 8. What changes underneath

- **Writes:** the app's first workspace writes, each an atm-lib call as the user, the same as the CLI's commands:
  `create_workspace`, `edit_workspace` (name, icon, color, order), `delete_workspace`, `add_workspace_project`,
  `remove_workspace_project`, `prune_workspace`. **I27 changes:** the app's commands write workspaces, on the user's
  action in the page only. The security architecture gets that row, and `build.rs`'s manifest lists the commands.
- **The server's write routes** for the webapp, the same atm-lib calls: `POST /api/v2/workspaces`,
  `PATCH /api/v2/workspaces/<w>`, `DELETE /api/v2/workspaces/<w>`, `POST /api/v2/workspaces/<w>/projects` (a project
  atm knows, by its ID in another workspace; never a path), `DELETE /api/v2/workspaces/<w>/projects/<p>`. They take
  the checks the review and inbox routes take (multi-project-api.md §2.9): the server's own `Origin`, the session
  token, JSON of at most 1 MB. ADR-003 §5's "the routes stay read-only" gets these as its second exception, and the
  security doc a row for them.
- **Folders:** *a folder* from the picker is the only path the page hands the app. atm-lib checks it as `atm db init`
  does: a real folder, no symlinked task folder (I6, I12). Starting a project there needs its own confirmation.
- **Tabs per workspace:** `app-tabs.svelte.ts` keys its lists by workspace, and the kept-windows file stores pinned
  tabs per workspace (a migration puts today's under the window's workspace).
- **The CLI:** `atm workspace edit <w> --name --icon --tint` and `atm workspace move <w> --before <other>` (the order).

## 8a. Alternatives considered (in the session)

- **Same tabs for every workspace, switching only the scope** (New Tab's list, All projects). Simpler, but a
  workspace would be a filter rather than a place, and IN-11 asked for Arc's spaces.
- **One window per workspace** (ADR-003 §5 as written): the switcher focuses or opens that workspace's window.
  Rejected: switching becomes window juggling, and a workspace can't be looked at in the window you're in.
- **A name-and-menu switcher** instead of icons: one button with the current workspace's name, and a menu with the
  others, *New workspace…* and *Manage…*. Rejected for the sidebar: it hides the other workspaces and their
  *waiting on you* counts. It stays as the webapp's title bar switcher (§7).

## 9. Decided in round 1 (Hakan, CR-242)

1. **A window isn't tied to a workspace:** it shows one at a time and switches freely. A note in ADR-003, no new ADR
   (§3).
2. **One Workspaces screen for every layout**, opened from *Configure Workspaces…* at the end of the project chooser
   in project-focused and the webapp; the webapp adds known projects only (§5.1, §5.4, §8).
3. **A folder without atm:** *Add project…* offers to set one up there (§5.1).
4. **Several windows** are supported (T-511): pinned tabs belong to the workspace, open tabs to the window (§3).
   Pinning is tab-focused's; project-focused shows the same tabs without pins.

## 9a. Decided in round 2 (Hakan, CR-242)

1. **No keyboard shortcuts for workspaces yet** (§4, §6).
2. **`+` opens the Workspaces screen on a new, unsaved workspace**, the one form for making a workspace (§5.1.1).

## 10. Implementation tasks

1. **atm-lib and the CLI:** a workspace's `icon` and `color`, its order, `atm workspace edit` and `move`.
2. **The app's workspace commands** (§8), each an atm-lib call as the user; I27's row in the security doc; their
   tests (each writes what the CLI's command writes).
3. **The server's workspace write routes** (§8), their checks and tests, the security doc's row, and ADR-003's note
   (both exceptions to read-only, and a window not tied to a workspace).
4. **Tabs per workspace:** `app-tabs` keyed by workspace, pinned tabs per workspace shared by windows, open tabs per
   window, the kept-windows file and its migration.
5. **The sidebar's switcher:** the icon row, `+` (the screen's new workspace), overflow, the swipe, right-click;
   `@webkit` specs.
6. **The Workspaces screen:** the list, a new workspace (§5.1.1), *Make active*, look, projects, *Add project…* (both
   ways in, setting up a new project from a folder), Remove, prune, Delete; for the app and the webapp.
7. **The project chooser's *Configure Workspaces…*, New Tab's *Add project…*, and the projects' right-click menu.**
8. **The Workspaces menu** (Rust, `menu.rs`), and the title bar switcher's icon and color.
