# Workspaces in the app (ATM-792)

**Status:** draft, designed with Hakan (inbox IN-11). The choices in §1 are his, made in the session on 2026-12-02.
§9 lists what's still open; §10 the tasks it would become.

Builds on [ADR-003](adr/ADR-003-workspaces.md) (workspaces as atm has them: named lists of projects in the state
folder, `default` always there), the [tab-focused layout](tab-focused-layout-design.md) (ATM-790: the sidebar of
New Tab, Pinned and Open) and the [sidebar overhaul](sidebar-overhaul-design.md) (ATM-728, which kept workspaces out
of the UI: "no new workspace UI", CR-135; IN-11 now asks for one).

## 1. In short (decided with Hakan)

- **A workspace is a space, as in Arc.** In the tab-focused layout each workspace has **its own Pinned and Open tabs**
  and its own New Tab scope. Switching swaps the sidebar's tabs in the same window (§3).
- **The switcher is a row of icons at the bottom of the sidebar:** one per workspace, its emoji or initial in its
  color, the current one filled, `+` for a new one (§4).
- **Projects are added and removed in three places** (§5):
  - the **workspace's page**: its name, icon and color, its projects with Remove, and *Add project…*;
  - **New Tab's chooser**: an *Add project…* row at the end of its projects;
  - **right-clicking a project** wherever one is listed: *Add to workspace ▸*, *Move to workspace ▸*, *Remove from
    this workspace…*.
- **A Workspaces menu** in the app's menu bar, in both layouts: switch, new, the workspace's page (§6).
- **Project-focused stays as the webapp is:** the title bar's switcher, plus the menu. Only tab-focused gets the
  sidebar's switcher (§7).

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
annotation "Click, ⌃1–9, or swipe sideways with two fingers on the sidebar" target="switcher" position=bottom
```

- **Each workspace keeps its own tabs:** Pinned (kept when the app quits) and Open (closed when it quits, as now). The
  app's kept-windows file (T-518) holds the pinned tabs per workspace, and remembers which tab was active in each.
- **Switching** shows the other workspace's tabs and its active tab. It closes nothing: Work's open tabs are still
  there when you come back, until the app quits.
- **A window shows one workspace at a time.** Two windows can show two workspaces, or the same one. The same one
  shares its pinned tabs, as a browser profile's windows do, but each window has its own open tabs. This replaces
  ADR-003 §5's "one window per workspace" with "a workspace per window, switchable"; an ADR-011 records it.
- **New Tab, All projects and search** cover the current workspace's projects, as now.
- **A tab of a project not in the workspace** (a link followed from another workspace's project) opens in this
  workspace's tabs. Its row shows the project's own mark, and its right-click offers *Add ATM to Work*.
- **The address** carries the workspace as ADR-003 has it (`/w/<w>/…`), so a deep link opens in the workspace it
  names, switching if needed.

## 4. The switcher

- **One icon per workspace**, in the workspaces' order: its emoji, or its first letter on its color. The current one
  is filled, and its name and project count show under the row. Hovering one shows its name and its *waiting on you*
  count (reviews, questions), so another workspace's work isn't lost from view.
- **`+`** creates a workspace: a name, an emoji and a color, in a small popover, then its page opens (§5.1).
- **More than about 6** (whatever fits the sidebar's width): the rest go into a `⋯` menu at the row's end.
- **Switching:** a click, `⌃1`–`⌃9` (the Workspaces menu shows them), or a two-finger swipe sideways on the sidebar,
  as Arc does.
- **Right-click an icon:** *Edit workspace…* (its page), *Move left / right*, *Delete workspace…* (not for `default`).
- **One workspace only** (most users): the row shows just that one and `+`, so it's discoverable without being in the
  way. The sidebar's hidden rail shows the current workspace's icon at its bottom.

### 4.1 What a workspace looks like: name, emoji, color

ADR-003's workspace file gains two optional fields, `icon` (one emoji) and `color` (one of the project colors,
ATM-795). Without them, a workspace shows its initial on a neutral color, so CLI-made workspaces need nothing. The
CLI sets them too: `atm workspace edit <w> --icon 💼 --color blue`.

## 5. Adding and removing projects

### 5.1 The workspace's page

A page like any other, opened from the switcher's right-click, the `+` popover, or the Workspaces menu
(`/w/<w>/settings`):

```wireframe {alt="The workspace's page: name, icon and color, its projects with Remove, and Add project"}
window "Workspace: Work" device=desktop:
  header:
    text "Workspace" bold size=large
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
annotation "Each row: Remove on hover, and Show in Finder" target="missing" position=right
annotation "A folder picker, or a project from another workspace" target="add" position=right
```

- **Add project…** offers two ways in, in one popover:
  - **from another workspace:** the projects atm already knows, listed with their logos, any of them added with a
    click;
  - **a folder:** the system's folder picker (the app only). atm finds the project in that folder, or offers to start
    one (`atm db init`'s work, after a confirmation that names the folder).
- **Remove** takes the project out of this workspace only. Its folder and its tasks are untouched, which the
  confirmation says. Its tabs in this workspace close; Pinned ones ask first.
- **Remove missing projects** is `atm workspace prune`.
- **Delete workspace…** asks, says how many projects it lists (they stay in their other workspaces and on disk), and
  closes its tabs. `default` can't be deleted, only renamed in its display name.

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
annotation "Opens the same popover as the workspace's page" target="addrow" position=right
```

### 5.3 Right-clicking a project

Wherever a project is listed (New Tab's chooser, All projects' cards and lists, a project tab's row in the sidebar):

- **Add to workspace ▸** the other workspaces, and *New workspace…*;
- **Move to workspace ▸** the same, removing it from this one;
- **Remove from Work…**, with the confirmation of §5.1.

## 6. The Workspaces menu (both layouts)

A new menu in the app's menu bar, between Go and Window:

| Item | Shortcut |
|---|---|
| each workspace, the current one checked | `⌃1`–`⌃9` |
| Next Workspace / Previous Workspace | `⌃→` / `⌃←` |
| New Workspace… | |
| Edit Workspace… (its page) | |
| Add Project to Workspace… | |

The menu is built by the app from `list_workspaces`, as the Window menu is from its windows.

## 7. The layouts and the webapp

| | Switcher | Workspaces menu | Adding and removing projects |
|---|---|---|---|
| **Tab-focused** | the icons at the sidebar's bottom (§4) | yes | the page, New Tab, right-click |
| **Project-focused** | the title bar's switcher, as the webapp | yes | the page (from the menu), right-click on All projects |
| **Webapp** | the title bar's switcher, as now | — (no menu bar) | §9, Q2 |

- **Project-focused has no tab list of its own per workspace**: switching opens the workspace's last page, as the
  webapp does now.
- **The title bar's switcher** (`WorkspaceSelector.svelte`) gains the workspace's icon and color, and *New workspace…*
  and *Edit workspace…* at its menu's end (in the app).

## 8. What changes underneath

- **Writes:** the app's first workspace writes, each an atm-lib call as the user, the same as the CLI's commands:
  `create_workspace`, `edit_workspace` (name, icon, color, order), `delete_workspace`, `add_workspace_project`,
  `remove_workspace_project`, `prune_workspace`. **I27 changes:** the app's commands write workspaces, on the user's
  action in the page only. The security architecture gets that row, and `build.rs`'s manifest lists the commands.
- **Folders:** *a folder* from the picker is the only path the page hands the app. atm-lib checks it as `atm db init`
  does: a real folder, no symlinked task folder (I6, I12). Starting a project there needs its own confirmation.
- **Tabs per workspace:** `app-tabs.svelte.ts` keys its lists by workspace, and the kept-windows file stores pinned
  tabs per workspace (a migration puts today's under the window's workspace).
- **The CLI:** `atm workspace edit <w> --icon --color` and `atm workspace move <w> --before <other>` (the order).

## 8a. Alternatives considered (in the session)

- **Same tabs for every workspace, switching only the scope** (New Tab's list, All projects). Simpler, but a
  workspace would be a filter rather than a place, and IN-11 asked for Arc's spaces.
- **One window per workspace** (ADR-003 §5 as written): the switcher focuses or opens that workspace's window.
  Rejected: switching becomes window juggling, and a workspace can't be looked at in the window you're in.
- **A name-and-menu switcher** instead of icons: one button with the current workspace's name, and a menu with the
  others, *New workspace…* and *Manage…*. Rejected for the sidebar: it hides the other workspaces and their
  *waiting on you* counts. It stays as the title bar's switcher in project-focused and the webapp (§7).

## 9. Open questions

1. **ADR-011:** "a workspace per window, switchable", with windows sharing a workspace's pinned tabs (§3). Do you want
   it as an ADR, or as a note in ADR-003?
2. **The webapp:** should it get the workspace page too? It can't pick folders, but it could add a project atm already
   knows and remove one, through new write routes (POST/DELETE, as the user, like the reviews' writes). Or should the
   webapp stay read-only for workspaces?
3. **Starting a project from a folder** (*Add project…* on a folder without atm): offer `atm db init` there, or only
   add folders that already are atm projects?
4. **Two windows on one workspace:** share pinned tabs live (a pin in one shows in the other, proposed), or keep each
   window's pins its own?

## 10. Implementation tasks

1. **atm-lib and the CLI:** a workspace's `icon` and `color`, its order, `atm workspace edit` and `move`.
2. **The app's workspace commands** (§8), each an atm-lib call as the user; I27's row in the security doc; their
   tests (each writes what the CLI's command writes).
3. **Tabs per workspace:** `app-tabs` keyed by workspace, the kept-windows file and its migration, switching in a
   window, ADR-011.
4. **The sidebar's switcher:** the icon row, the `+` popover, overflow, `⌃1`–`⌃9`, the swipe, right-click; `@webkit`
   specs.
5. **The workspace's page:** look, projects, *Add project…* (both ways in), Remove, prune, Delete.
6. **New Tab's *Add project…* and the projects' right-click menu.**
7. **The Workspaces menu** (Rust, `menu.rs`), and the title bar switcher's icon, color and new items.
8. **The webapp**, if §9 Q2 says so.
