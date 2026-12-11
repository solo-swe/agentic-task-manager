# The simplified, personalized shell (ATM-901)

**Status:** draft, for review with Hakan (inbox ATM-IN-36). §10 lists what is still to settle; §11 the tasks it
becomes.

Replaces the two app layouts of the [tab-focused layout design](tab-focused-layout-design.md) (ATM-790) and the
items and sub-tabs of the [sidebar overhaul](sidebar-overhaul-design.md) (ATM-728) with one layout, flat tabs and a
Customization section. It keeps the [workspaces design](workspaces-sidebar-design.md) (ATM-792): a workspace's own
pinned and open tabs, and the switcher at the sidebar's bottom.

## 1. In short

- **Flat tabs.** No tabs with sub-tabs: Tasks becomes **Kanban**, **Dependencies** and **Task List**, and Analysis
  goes, its **Progress** and **Agents** becoming tabs of their own. With only one tab enabled, its page shows with no
  tab bar at all.
- **The sidebar's Projects section,** above Pinned and Open: one row per project in the workspace, permanent and
  reorderable, then **All Projects**, with more than one project. Clicking a row shows that project with the tabs
  you enabled. **+ New Tab goes.**
- **One layout.** The Project-focused / Tab-focused choice goes: the app is the sidebar layout. The **web app** is
  the same without the sidebar: its project chooser is the chevron menu.
- **Customization,** a new Settings section where everyone customizes their own atm: the project's tabs and All
  Projects' tabs (which, in which order), the task cards' chips (which, in which order, text or color), and the
  progress and activity pills (hidden, basic or advanced). Your choices are the same in every project, in the app and
  in every browser, and change nothing for anyone else working on the same project.
- **A minimal start.** A new user sees a project's Kanban; All Projects' Overview without its timeline strip; task
  cards showing only their priority (the `P1` badge, one of the small labels on a card, called chips here, §5.2); and
  the Progress and Activity pills in the header (the ring with `75%`, and the sparkline of tasks done) as plain
  information rather than buttons that open their details (basic, §5.3). Everything else is a setting away.
- **Nothing is shown but disabled.** A tab that isn't enabled isn't in the tab bar at all, and a link to it still
  opens it (§2.3). What shows always works; Customization decides what shows, never what works. The one exception is
  the basic pills, which show information without opening anything (§5.3, §10.3).

## 2. Flat tabs

### 2.1 The tabs

A project's **tabs** are its views (Kanban, Task List, Code Reviews, …), in the row along the top of its page.
**Enabling a tab** means checking it in Settings ▸ Customization (§5.1): from then on it's in that row in every
project. A tab that isn't enabled isn't in the row. Its page still exists and opens from a link (§2.3), but you don't
see it all the time. This has nothing to do with the sidebar: the sidebar holds the projects and the pages you opened
(Pinned, Open), not a project's tabs.

| A project's tabs | Today | Address (unchanged) |
|---|---|---|
| Overview | Overview | `/projects/<id>/project` |
| Inbox | Inbox | `…/inbox` |
| **Kanban** | Tasks ▸ Board | `…/kanban` |
| **Dependencies** | Tasks ▸ Dependencies | `…/graph` |
| **Task List** | Tasks ▸ List | `…/list` |
| Timeline | Timeline | `…/timeline` |
| Code Reviews | Code Reviews | `…/reviews` |
| Documents | Documents | `…/documents` |
| **Progress** | Analysis ▸ Progress | `…/progress` |
| **Agents** | Analysis ▸ Agents | `…/agents` |

| All Projects' tabs | Today | Address (unchanged) |
|---|---|---|
| Overview | Overview (the project cards) | `/projects` |
| **Kanban** | Tasks ▸ Board (the Omniboard) | `/board` |
| **Task List** | Tasks ▸ List | `/list` |
| Timeline | Timeline | `/timeline` |
| Code Reviews | Code Reviews | `/reviews` |
| **Progress** | Analysis ▸ Progress | `/progress` |
| **Agents** | Analysis ▸ Agents | `/agents` |

- **Every view already has its own address** (`tabs.ts`'s `VIEWS`, `address.ts`'s `OVERVIEW_TABS`), so no address
  changes and every old link still opens its page. What goes is the grouping into items (`PROJECT_ITEM_VIEWS`,
  `ALL_ITEM_VIEWS`, `SubTabs.svelte`); the tab bar lists the views themselves.
- **Board becomes Kanban and List becomes Task List**, as IN-36 names them; the addresses keep `kanban` and `list`.
- **A project opens on its first enabled tab,** not always on its Overview (today's `DEFAULT_VIEW`). **Kanban
  comes first** in the default order (§5.1), so a project opens on its board: for a new user, and for someone upgrading
  with every tab enabled (§7), until they move another tab before it. (Ebru, CR-279: open on the Kanban board, at
  least when starting out.)
- A **review's** own page keeps its Overview · Diffs · Comments: they are the parts of one page, not tabs of the
  project. This design leaves the review page as it is. Simplifying it (which of its buttons most people need, and
  what each does) is worth its own design (Ebru, CR-279), not this one.

### 2.2 One tab: no tab bar

The **tab bar** is the row of a project's tabs under its header (*Kanban · Task List · Code Reviews*). It shows when
two or more tabs are enabled. With only one, such as the default Kanban, there's nothing to switch between, so the
row isn't drawn and the board starts right under the header. The sidebar (Projects, Pinned, Open) is there either
way.

```wireframe {alt="A project with only Kanban enabled: the header and the board, no tab bar"}
window "atm, ATM with one tab" device=desktop:
  row:
    col 240:
      panel id=sidebar:
        section "Projects":
          button "ATM · Agentic Task Manager" primary
          button "CMD · CompMD"
          button "All Projects"
        separator
        section "Pinned":
          list:
            item "ATM - CR-275"
        separator
        section "Open":
          list:
            item "ATM - ui-simplification-design.md"
    col fill:
      header:
        row justify=between:
          text "ATM · Kanban" bold
          row:
            input placeholder="Search tasks"
            button "Filters"
            text "◔ 75% · ▁▃▅" muted id=pills
      panel id=page:
        text "The board, the whole height under the header: no tab bar" muted
annotation "Basic pills: plain text with a tooltip (§5.3)" target="pills" position=bottom
annotation "One tab enabled: its page, no tab bar" target="page" position=left
```

- The header still names the page (`ATM · Kanban`), so you know what you're looking at and can search, filter and
  see the pills as today.
- **Several tabs** show as today's item tabs do (`ItemTabs.svelte`), one level only, in your order. Right-click
  on a tab: *Hide this tab*, *Customize tabs…* (§5).

### 2.3 A link to a tab not enabled

**A link always works.** A link to a project's Code Reviews, Inbox or Progress, from an agent, a review, a task, the
command line or *N need you*, opens that page even if you haven't enabled its tab: the tab bar shows it at its
end, marked as visiting (dashed), with *Add to my tabs* beside it, until you leave it. Nothing is enabled behind
your back.

## 3. The sidebar (the app)

**Workspaces, in short** (they exist already: ADR-003, ATM-792). A workspace is a named set of projects, such as
*Work* with four projects and *Home* with two, so you see only the projects that belong together. Everyone has a
`default` workspace, and many people never need another. The switcher at the sidebar's bottom changes workspace. The
Projects section then lists that workspace's projects, and Pinned and Open show that workspace's own tabs. A project
can be in several workspaces. This design doesn't change workspaces. It only puts their projects at the top of the
sidebar.

```wireframe {alt="The app's sidebar: Projects above Pinned and Open, the workspace switcher at the bottom; a project with three tabs enabled"}
window "atm, the new shell" device=desktop:
  row:
    col 260:
      panel id=sidebar:
        row:
          button "‹"
          button "›"
          spacer
          button "Hide" icon="panel-left"
        section "Projects" id=projects:
          button "ATM · Agentic Task Manager" badge="2" primary
          button "CMD · CompMD"
          button "WEB · Website" badge="1"
          button "All Projects (outlined)" id=all
        separator
        section "Pinned" id=pinned:
          list:
            item "ATM - Code Reviews"
        separator
        section "Open" id=open:
          list:
            item "ATM - CR-275"
            item "ATM - ATM-902"
            item "CMD - compmd-viewer-design.md"
        separator
        row id=switcher:
          button "💼" primary
          button "🏠"
          button "+"
    col fill:
      header:
        text "ATM" bold
      tabs:
        tab "Kanban" active
        tab "Task List"
        tab "Code Reviews" badge="1"
      panel:
        text "The project's page, in your tabs and order" muted
annotation "The workspace's projects: always there, reordered by dragging" target="projects" position=right
annotation "Under the projects, set apart and fixed; only with more than one project" target="all" position=right
annotation "As today: pages opened from links, kept or closed on quit" target="open" position=right
```

### 3.1 The Projects section

- **One row per project in the current workspace,** in your order, then **All Projects**, which shows only
  when the workspace has more than one project. It stays under the projects but set apart: outlined, and not
  reorderable, so it's clear it isn't a project but all of them (Ebru, CR-279).
- **A row is a tab that can't be closed:** like a pinned, frozen tab today, but permanent. There is no × on it, no
  *Unpin* or *Unfreeze* in its menu, and no snowflake: it can only be moved. (Today, a **pinned** tab is one kept in
  the Pinned section, which stays when the app quits, while open tabs close. A **frozen** tab, marked with a snowflake,
  stays on its page: a link clicked in it opens in a new tab instead of taking it elsewhere. A tab can be either or
  both. A project's row is both, always: it is always there, and always shows its project.)
- **Its title is the project's name.** Open, the sidebar shows the full name (`ATM · Agentic Task Manager`). Closed, its
  rail shows the project's logo (`meta.logo`), or, without one, the project's key in its color, as cards do now.
- **Its badge** counts what waits on you in that project: inbox items asked of you, reviews waiting on you,
  tasks blocked on them. These are the same counts *N need you* adds up.
- **Reordering:** drag, or ⌥↑ and ⌥↓ on the focused row. Your order is kept for each workspace (§6).
- **Right-click:** *Open in New Tab* (a copy in Open, which can then be pinned or frozen as any tab), *Copy Link*,
  *Move to workspace ▸*, *Remove from this workspace…* (the workspaces design's own items).
- **A project added to the workspace** shows at the end, before All Projects. A project removed loses its row, and any
  of its pages open in Pinned or Open stay until closed.

### 3.2 What a row shows, and where links go

- **Clicking a row** shows the project with its enabled tabs (§2), on the tab it was last on.
- **A row is frozen:** a link in its pages that leaves its tabs, such as a review, a document, a task's page or another
  project, opens as a new tab in **Open**, as a frozen tab's links do today (ATM-890). Moving between its own tabs
  stays in the row. So a project's page is always one click away, and the pages opened from it collect in Open.
- **A card's click** opens the task's page in a new open tab. If that task's page is already open, it goes to that
  tab instead of opening a second one. ⌘-click opens the task's page in the background.
- **Pinned and Open** work as today: drag between them, right-click ▸ Pin, Freeze, Duplicate, Close; open tabs close
  when the app quits.
- **The workspace switcher** stays at the sidebar's bottom (ATM-792): switching changes the Projects section to the
  other workspace's projects, and its Pinned and Open tabs, as now.

### 3.3 What goes

- **+ New Tab,** its page (`/new`, `NewTabPage.svelte`) and File ▸ New Tab (⌘T). `/new` still opens, as the
  workspace's first project row, so old links don't break. ⌘1 to ⌘9 select the Projects rows instead.
- **The layout setting** (Settings ▸ Appearance ▸ Layout) and the project-focused tab strip in the title bar
  (`layout` in the prefs, `LAYOUTS` in `appearance.ts`).
- **Sub-tabs** (`SubTabs.svelte`) under a project's or All Projects' header.

## 4. The web app

```wireframe {alt="The web app: no sidebar; the chevron menu lists the workspace's projects and All Projects, then Configure Workspaces"}
window "atm in a browser" device=desktop:
  header:
    row justify=between:
      combo "ATM" options="ATM · Agentic Task Manager, CMD · CompMD, WEB · Website, All Projects, Configure Workspaces…" id=chevron
      row:
        input placeholder="Search tasks"
        button "Filters"
        text "◔ 75% · ▁▃▅" muted
  tabs:
    tab "Kanban" active
    tab "Task List"
    tab "Code Reviews" badge="1"
  panel:
    text "The same page as in the app, in the same tabs as yours there" muted
annotation "The Projects section, as a menu: the same order, the same rows" target="chevron" position=right
```

- **The same shell without the sidebar.** The chevron menu lists the Projects section's rows in your order,
  All Projects among them as in the sidebar, then *Configure Workspaces…* (CR-242). The browser's own tabs are its
  tabs.
- **The same Customization** (§5): your tabs, chips and pills, whichever browser shows them.
- **A card's click** opens the task's details over the page, as today: the web app has no Open section to put a tab
  in. ⌘-click opens the task's page in a new browser tab.
- **Workspaces:** the chevron shows the current workspace's projects. Another workspace is chosen in Configure
  Workspaces, which is where ATM-907 removes the leftover workspace selector beside the chevron.

## 5. Customization

A new section of Settings, after Appearance. In the app, it's in Settings (⌘, or the ⋯ button), as today's
settings are. In the web app, today's settings are a small popup under the ⋯ button at the top right (mode, theme,
auto-refresh). Customization needs more room, so the popup gets a *Customize…* entry that opens it as a dialog.

```wireframe {alt="Settings, Customization: the default project view and the All Projects view as ordered lists with checkboxes, a project's own view, then cards and pills"}
window "Settings ▸ Customization" device=desktop:
  row:
    col 200:
      button "Appearance"
      button "Customization" primary
    col fill:
      section "Default project view" id=ptabs:
        checkbox "⠿ Kanban" checked
        checkbox "⠿ Task List"
        checkbox "⠿ Dependencies"
        checkbox "⠿ Overview"
        checkbox "⠿ Inbox"
        checkbox "⠿ Code Reviews"
        checkbox "⠿ Documents"
        checkbox "⠿ Timeline"
        checkbox "⠿ Progress"
        checkbox "⠿ Agents"
      section "All Projects view":
        checkbox "⠿ Overview" checked
        checkbox "Show the timeline strip on Overview"
        checkbox "⠿ Kanban"
        checkbox "⠿ Task List"
        checkbox "⠿ Code Reviews"
        checkbox "⠿ Timeline"
        checkbox "⠿ Progress"
        checkbox "⠿ Agents"
      section "ATM view" id=projview:
        checkbox "Use the default project view" checked
      section "Task cards" id=chips:
        checkbox "⠿ Priority · as text" checked
        checkbox "⠿ Kind · as text"
        checkbox "⠿ Labels · as color"
        checkbox "⠿ Components · as text"
      section "Progress and activity pills":
        radio "Hidden" group="pills"
        radio "Basic: plain information, with its tooltip" group="pills" selected
        radio "Advanced: buttons that open their details" group="pills"
      row:
        button "Show everything"
        button "Back to the defaults"
annotation "Checked: shown; drag ⠿, or ⌥↑ ⌥↓, to reorder" target="ptabs" position=left
annotation "Text or color, chosen per chip" target="chips" position=left
annotation "One per project; unchecked, the project gets its own tabs" target="projview" position=left
```

### 5.1 Views: which tabs, in which order

A **view** is the set of tabs a page shows, in its order. Customization names them for what they set (Ebru, CR-279):

- **Default project view:** the tabs every project shows, unless it has its own.
- **All Projects view:** All Projects' tabs.
- **A project's own view** (*ATM view*, *CMD view*, …): one per project, starting as *Use the default project view*.
  Unchecked, that project gets its own tabs and order, starting from a copy of the default. Also reached from a
  project's row: right-click ▸ *Customize ATM view…*.

Each view is an ordered list, each tab checked or not; drag (or ⌥↑ and ⌥↓) to reorder. At least one tab stays
checked in each: the last one can't be unchecked.

- **Defaults:** the default project view shows **Kanban** only; the All Projects view shows **Overview** only, with
  its timeline strip (`AllTimelineStrip`) hidden. The strip's checkbox sits under Overview. No project has its own
  view until you give it one.
- The views are yours, the same in the app and the web app (§6).
- **Per project: tabs only, for now.** The chips and the pills stay one setting for every project (§10.9).
- **Beyond tabs** (Ebru, CR-279): customizing the layout itself (where the sidebar, the header and the pills go) is a
  further idea, not part of this design.
- **Shortcuts to it:** right-click a tab ▸ *Hide this tab* or *Customize this view…*, and the visiting tab's *Add to my
  tabs* (§2.3).

### 5.2 Task cards' chips

- **Four chips can be shown:** **priority**, **kind** (the task's type: feature, bugfix, …), **labels** and
  **components**. Each can be checked or not, moved in order, and shown **as text** (today's badge, its name) or
  **as color** (a small swatch in the chip's color, its name in its tooltip and for screen readers).
- **Default:** priority only, as text, for now (Ebru, CR-279: easy to change later). What a card should show by
  default deserves more thought and some research with users: a later task (§11).
- **What stays as it is:** the chips that say a task's state rather than describe it: its sprint (on the boards that
  show it), its stage, its review state, *with you*, its branch and *Next up*. They show when they apply, as today.
- The same chips apply to every card: Kanban, the Omniboard, and the Task List's rows where they show chips.

### 5.3 The pills

The two small buttons at the right of a project's header and All Projects', beside the search: **Progress** (a ring and
the share of tasks done; clicked, the progress details) and **Activity** (a sparkline of tasks done over time;
clicked, the activity details). In the code, `ProgressWidget` and `ActivityWidget`.

| Setting | What shows |
|---|---|
| **Hidden** | nothing |
| **Basic** (default) | what the pills show today, Progress's ring and percentage (`75%`) and Activity's sparkline of tasks done, as plain information: not a button, no popup, the tooltip still saying what it is (*Progress: 12 of 16 tasks done*) |
| **Advanced** | today's pills: buttons that open the progress and activity popups |

Basic is drawn as text, not as a button (no border, no hover, no chevron), so it doesn't look clickable.

**The default is open (§10.3).** Basic was chosen because the numbers are useful from day one and the popups are for
people who go looking. But a pill that shows something and does nothing when clicked can feel broken (Ebru, CR-279).

### 5.4 Show everything, and back

**Show everything** checks every tab and chip and sets the pills to advanced: today's dashboard, flat. **Back to the
defaults** returns to §5.1 to §5.3's defaults. Both ask before changing anything.

## 6. Where it is kept

- **With your atm, not in each browser.** Today's preferences (`lib/prefs.ts`) live in each browser's `localStorage`
  and the app's web view, so the app and each browser have their own. Customization should be the same wherever you
  open atm, so atm keeps it for you, as it keeps your workspaces: in a store of its own (atm-db's
  `CustomizationStore`, a part of the runtime beside the `WorkspaceStore`), whose backend decides where it goes.
  Nothing goes in a project's files, so each of the people on a project keeps their own.
- **Read and written** through `atm service` for the web app (`GET` and `PUT api/v1/customization`, with an `ETag`,
  the store's revision, so two windows don't overwrite each other) and through an app command for the app, both from
  atm-lib.
- **The Projects section's order** is the workspace's own: a workspace's record keeps its projects in your order
  already, so the app and the web app's chevron read it there. Customization doesn't keep a second copy.
- **Unknown entries are ignored:** a tab or chip a newer atm added and an older one doesn't know, or one that's gone,
  is skipped, and missing ones take their default (off, at the end).
- **When the server can't be reached,** the dashboard uses its last copy in `localStorage`, then the defaults.
- **Security:** the route is a new entry point. `docs/security-architecture.md` gets it in the same change
  (same-origin, its JSON's size limit, the schema checked on write).

## 7. The upgrade

- **Customization:** someone whose preferences come from an earlier version (any prefs kept) starts with **Show
  everything**, so no tab, chip or pill they use disappears. Someone new starts minimal (§5).
- **An invitation to try the minimal style** (Ebru, CR-279), shown once after the update, at the page's corner, never
  over the work. It's a small preview: the same sample card and header drawn twice, *Everything* (as now) beside
  *Minimal* (the defaults), with **Try minimal** and **Keep everything**. Trying it switches at once and leaves a
  *Switch back* in the same corner for a while, and in Customization for good. Either answer puts the invitation
  away; What's new says where Customization is.
- **The layout choice** is dropped. Both layouts become the sidebar layout.
- **Open and pinned tabs,** in each workspace:
  - a tab showing one of a project's tabs (`/projects/<id>/<view>`) becomes that project's row, on that tab. If there
    are several, the active one wins;
  - All Projects' tabs likewise become the All Projects row;
  - a review, a document, a task's page: stays where it was, in Pinned or Open, frozen or not;
  - a New Tab is closed.
- **The tab strip's tabs** (project-focused) follow the same rules: they are the same list (`app-tabs.svelte.ts`).

## 8. What changes elsewhere

The Gamification sprint's designs start from this shell. Each must now assume it, and stop mentioning the layout
choice, + New Tab and sub-tabs.

- **Levels and progress (ATM-888, `docs/levels-design.md` → `docs/gamification-design.md`):**
  - **Level-6 (Layouts) goes:** there is one layout. Customization takes its place as a level of its own: making atm
    yours.
  - **A level offers tabs; it doesn't show them.** Customization is what decides what shows, so opening a level
    offers its tabs and settings: *Code reviews are open: add the Code Reviews tab?* Its *Show it now* enables them.
    A link still opens a page anyway (§2.3).
  - **Show everything** is Customization's (§5.4), not a levels setting of its own.
  - **Level-4 (several projects)** happens by itself: All Projects appears in the Projects section with a second
    project.
  - **Level-8 (Analysis)** is the Progress and Agents tabs, and the pills' advanced setting.
- **The first run (ATM-882, `docs/oobe-design.md`):**
  - the welcome's step 3, *Pick a layout*, goes. It may become *Choose your tabs*, linking to Customization;
  - the tour has two paths, the app's and the web app's, not three: Projects section (app) or the chevron (web), the
    project's page and its tabs, the board and a card, a task's page, *N need you*, **Customization**, the workspace
    switcher (app) or Configure Workspaces (web), Help;
  - New Tab and the layouts are no longer steps.
- **The Help (ATM-881, `docs/help-overhaul-design.md`):** the topic *the layouts and tabs* becomes *Projects, tabs and
  Customization*, with pictures of the one layout and of the web app. Tasks' and Analysis' views are described one
  tab each.
- **The hints (ATM-793):** *the layout can be chosen* goes. In its place: *more tabs are in Customization* (on a
  project with one tab, after a week), *cards can show more* (chips), *the pills can open details* (basic pills).
  Freezing a tab (ATM-890's hint) now concerns Pinned and Open only; the Projects rows are always frozen.

## 9. Accessibility

- The Projects section is a list of tabs (`role="tablist"`, vertical), its rows reorderable from the keyboard
  (⌥↑, ⌥↓) and announced (*ATM moved to position 2 of 4*).
- A project's tab bar keeps the arrow keys between its tabs, as the sub-tabs do now.
- Customization's lists are checkboxes in order, reordered by drag or the same keys, never drag alone.
- A chip shown as color keeps its name for screen readers and in its tooltip; a basic pill keeps its tooltip and is
  plain text, not a button.

## 10. To settle

This is the **first iteration** (Ebru, CR-279): what is still open below ships as written here, and is revisited
once it has been used (ATM-916; §10.9 is ATM-915).

1. ~~**Where Customization is kept**~~ Decided (Ebru, CR-279): with atm, in a store of its own, through a new
   API route (§6), so it's the same in the app and every browser.
2. ~~**Existing users**~~ Decided (Ebru, CR-279): Show everything, and a one-time invitation to try the minimal
   style (§7).
3. **The pills' default:** basic (§5.3), information that can't be clicked, which may feel broken (CR-279); or
   advanced, today's buttons, so what shows always works; or hidden like the other extras. And does basic stay as a
   setting at all, or are the pills just shown (advanced) or hidden?
4. **A card's click in the app:** the task's page in a new open tab (§3.2), as a frozen tab does today, or its details
   over the board, as in the web app (no Open tab per task looked at)?
5. **The Projects order:** per workspace (§6), or one order for all your projects?
6. **The state chips** (sprint, stage, review state, branch, *with you*): always shown as now (§5.2), or in
   Customization too?
7. ~~**What a new user's card shows**~~ Decided (Ebru, CR-279): priority only for now (§5.2); what it should be is
   a later task, with some research (§11).
8. ~~**Where All Projects goes**~~ Decided (Ebru, CR-279): under the projects, set apart (outlined) and not
   reorderable (§3.1).
9. **Per-project views beyond tabs:** a project's own view sets its tabs (§5.1). Should it set its chips and pills
   too, or do those stay the same everywhere?

## 11. Tasks

The sprint's tasks, in order, each as it stands with this design's details:

1. **ATM-902, flat tabs:** the views as tabs (§2.1), no sub-tabs, one tab with no bar (§2.2), the visiting tab
   (§2.3), the new names (Kanban, Task List), a project opening on its first tab.
2. **ATM-903, Customization's tabs:** the section (§5.1), the stored customization (§6: the store, the route,
   the app command, the local copy, unknown entries), and its security entry (§10.1).
3. **ATM-904, the Projects section and one layout:** §3 and §4, and the upgrade of tabs and the layout (§7).
4. **ATM-905, the chips:** §5.2.
5. **ATM-906, the pills:** §5.3.
6. **ATM-907, the leftover workspace selector:** §4's last point.

ATM-903's description changes with §5.1: views (default, All Projects, a project's own), not one list for every
project.

Then the Gamification sprint's designs (ATM-888, ATM-882, ATM-881, ATM-793) are revised as §8 says.

**Later, from CR-279**, in the backlog:
- **ATM-912:** what a task card shows by default: research with users, then the default chips (§5.2).
- **ATM-913:** a simpler code review page, with fewer and clearer buttons (§2.1).
- **ATM-914:** customizing the layout itself, beyond tabs (§5.1).
- **ATM-915:** a project's own view setting its chips and pills too (§10.9).
- **ATM-916:** revisiting the first iteration's open choices (§10.3 to §10.6).
