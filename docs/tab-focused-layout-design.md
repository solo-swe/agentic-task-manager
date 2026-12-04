# The tab-focused layout, and a setting for the layout (ATM-790)

**Status:** draft, for review with Hakan (inbox IN-9). §8 lists the questions to settle; §9 the tasks it would
become.

Builds on [the sidebar overhaul](sidebar-overhaul-design.md) (0.44.0: a scope selector and six items) and
[the tabs design](tabs-and-navigation-design.md) (a tab is a place with its own history, every page has an address).

## 1. In short

- **The app gets a layout setting** (Settings ▸ Appearance ▸ Layout): **Project-focused**, the default, and
  **Tab-focused**. The webapp has no setting: it is project-focused, as now.
- **Project-focused** is the webapp's page in the app's window: tabs in the title bar, each with its project chooser
  (the chevron) and its items as tabs under it; no sidebar. **+** opens a tab on All projects. It is the simpler
  layout, for one or two projects or for one tab holding everything about a project: roughly **one tab per project**,
  and no pinning or freezing (§4).
- **Tab-focused** is after Arc's sidebar: the tabs move into the sidebar, which takes the window's full height:
  **New Tab**, then the **pinned** tabs, then the **open** ones. The page takes the rest of the window, with no tab
  strip above it. A task and a document are pages of their own, opened in a tab, never popups. Open tabs close when the
  app quits; pinned ones stay.
- **The scope selector goes** in both layouts: in project-focused the tab's chevron is the scope, in tab-focused the
  New Tab chooser is. That's what answers IN-9's first and fourth problems (§2).

## 2. IN-9's five problems, answered

| Problem (IN-9) | Project-focused | Tab-focused |
|---|---|---|
| 1. The scope is hard to see: *All projects* reads as a heading | The scope is the tab's own chevron, as in the webapp: the project is what the tab shows | No scope selector: New Tab's chooser asks for the scope first, in a column of its own |
| 2. The sidebar only highlights what is open, and can't tell Code Reviews from CR-171 | No sidebar | The sidebar *is* the tabs: `ATM - Code Reviews` and `ATM - CR-171` are two rows, each named by its page |
| 3. Reviews open as tabs, documents and task details as popups | As the webapp: popups, over the page in the tab | A task and a document are pages, in the tab, like a review (§5) |
| 4. A moment where the sidebar's scope and the open tab disagree | Nothing to disagree with: the chevron is the tab's | Nothing to disagree with: a tab row names its own page |
| 5. The webapp is easier than the app for one project | It is the webapp's layout | One project's pages, pinned, are a click each |

## 3. The setting

- **Where:** Settings ▸ Appearance, beside the theme: *Layout: Project-focused · Tab-focused*, with a line under
  each saying what it is.
- **Kept per user**, with the app's other settings, and applied at once: the window redraws in the other layout,
  with the same tabs and the active one still shown. Each tab keeps its address and history (§7).
- **The default is Project-focused** (IN-9: tab-focused is enabled in Settings).

## 4. Project-focused

```wireframe {alt="The app, project-focused: tabs in the title bar, each with its project chooser; the project's items as tabs; the page under them"}
window "atm, project-focused" device=desktop:
  header:
    row justify=between:
      tabs:
        tab "ATM - Tasks" active
        tab "CMD - Code Reviews"
        tab "All - Tasks"
      button "+" id=plus
  row justify=between:
    combo "ATM" options="All projects, ATM, CMD, LFB" id=chevron
    tabs:
      tab "Overview"
      tab "Inbox" badge="2"
      tab "Tasks" active
      tab "Code Reviews" badge="1"
      tab "Documents"
      tab "Analysis"
  panel:
    text "The page: the Board, its cards' details open over it, as the webapp" muted
annotation "The tab's project: another one chosen changes this tab, as the webapp's chooser does" target="chevron" position=left
annotation "A new tab on All projects" target="plus" position=right
```

- **The webapp's page** in each tab: the project chooser, the items as tabs, the page. What the webapp does, it does
  (`Header.svelte`, `ItemTabs.svelte`), including the details and the document viewer over the page.
- **The tab strip** stays in the title bar, as today, with +, drag, More ⌄, and right-click.
- **+ opens a tab on All projects' Overview** (IN-9), not the chooser: the chevron picks the project from there.
- **No sidebar**, and no sidebar toggle.
- **Roughly one tab per project.** A tab holds everything about its project: its pages are the item tabs, a task and
  a document open over the page. So opening a project that already has a tab goes to that tab instead of opening
  another: the chevron choosing it, *Open in New Tab* on it, and ⌘-click (or *Open in New Tab*) on one of its items,
  which then opens in that project's tab: as a plain click when it is this tab's project, in the background in the
  other tab otherwise (⇧⌘-click brings that tab forward). A link to another project with no tab still opens one.
  It is a soft rule, not a limit: tabs brought over from tab-focused (§7) stay as they are.
- **No pinning and no freezing:** a workspace has few projects, so one tab each needs neither. A tab's right-click has
  no *Pin*, *Unpin*, *Freeze* or *Duplicate*, and the strip shows no snowflake and no pin mark. Both are tab-focused's
  (§5.1).

## 5. Tab-focused

```wireframe {alt="The app, tab-focused: the sidebar holds New Tab, the pinned tabs and the open tabs, full height; the page takes the rest"}
window "atm, tab-focused" device=desktop:
  row:
    col 260:
      panel id=sidebar:
        row:
          button "‹"
          button "›"
          spacer
          button "Hide" icon="panel-left"
        button "New Tab" icon="plus" id=newtab
        section "Pinned" id=pinned:
          list:
            item "ATM - Tasks"
            item "ATM - Inbox"
            item "All - Code Reviews"
        separator
        section "Open" id=open:
          list:
            item "ATM - CR-171"
            item "ATM - ATM-790"
            item "ATM - tab-focused-layout-design.md"
            item "CMD - Tasks"
    col fill:
      header:
        text "ATM - CR-171" bold
      tabs:
        tab "Overview" active
        tab "Diffs"
        tab "Comments"
      panel:
        text "The review's page, the window's full height" muted
annotation "The chooser of scope and item, in a new tab" target="newtab" position=right
annotation "Kept when the app quits; drag a tab here, or right-click ▸ Pin" target="pinned" position=right
annotation "Closed when the app quits; the newest at the bottom" target="open" position=right
```

### 5.1 The sidebar

- **Top to bottom:** the window's controls (traffic lights, Back and Forward, the sidebar toggle), **New Tab**,
  **Pinned**, a line, **Open**. Hidden, it leaves a rail of the tabs' icons (ATM-771): the sidebar itself, its labels
  hidden, row for row (ATM-893), as Chrome's vertical tabs collapse: New Tab as **+**, Pinned as **P**, Open as **O**,
  each tab's icon on its row's line. Showing or hiding it (the toggle, or a hover over the rail) moves no row up or
  down, and the sidebar shown over the rail is scrolled as the rail was.
- **A tab's row:** its item's icon, its title (`ATM - Tasks`, `ATM - CR-171`, `ATM - ATM-790`), the project's color
  (ATM-795) as a mark at its left edge, a badge where its page has one (Inbox: new items; Code Reviews and a review:
  waiting on you), and × on hover. The active tab's row is selected.
- **Moving tabs:** drag within a section, or between Pinned and Open; right-click ▸ Pin / Unpin, Freeze / Unfreeze
  (ATM-890), Duplicate, Close, Close Others, Move to New Window, Copy Link. Pinning and freezing are this layout's
  only (§4).
- **New Tab** (and ⌘T, File ▸ New Tab) opens the chooser of scope and item (`/new`), as now, in a new open tab at the
  bottom of Open (ATM-785's rule).
- **Long lists** scroll within their section; Pinned is never scrolled out of reach (it takes at most half the
  height, then scrolls itself).

### 5.2 The page

- **No tab strip above it**, and no item tabs: the page's own sub-tabs (Board · List · Dependencies, Overview · Diffs ·
  Comments) stay under its header, as they are now.
- **The title bar** over the page shows the tab's title and the page's pills, and drags the window.
- **A link in the page opens in the same tab**, as the tabs design has it, and ⌘-click in a new open tab. So a card
  opens its task's page in place, and Back returns to the board.

### 5.3 What becomes a page

| Page | Address (new) | Today |
|---|---|---|
| One task | `/projects/<id>/tasks/<key>` | the details panel over the page (`?task=`) |
| One document | `/projects/<id>/documents/<path>` | the document viewer over the page (`?doc=`) |

- **The task's page** is the details panel's content at the page's width: its header and actions, then its
  description, notes, dependencies, review and history. Back returns to where it was opened from.
- **The document's page** is the viewer's content at the page's width: the gutter, the contents, find, Open on
  GitHub. A link to a line (`#L40`) scrolls there.
- **Both addresses work in either layout and in the webapp:** a link to one opens that page. In project-focused and in
  the webapp, a click on a card still opens the details over the page, as now; only tab-focused turns those clicks
  into pages.

### 5.4 Quitting and coming back

- **Pinned tabs are kept** with their address and history (the app's kept windows, T-518).
- **Open tabs close when the app quits** (IN-9, as Arc's do). The window comes back with its pinned tabs, the one
  last active if it was pinned, else the first; with none pinned, one tab on New Tab.
- **Closing a window** closes its open tabs too. A Reload (ATM-584) keeps both: it isn't a quit.

## 6. The webapp

Unchanged: project-focused, the browser's tabs being its tabs. The two new pages' addresses (§5.3) work there too.

## 7. Switching layouts

- **The tabs are the same in both:** one list of tabs per workspace, each an address and a history
  (`app-tabs.svelte.ts`), so switching layouts keeps where you are. The layout only decides where they're drawn.
  Tab-focused's own fields, whether a tab is pinned or frozen, are kept but **hidden in project-focused**: there the
  pinned tabs are ordinary tabs in the strip (in the list's order, pinned first), with their titles and ×, no pin mark
  and no snowflake, and a frozen tab's links move it as any tab's do. Back in tab-focused, they are pinned and frozen
  again. (Drawn as icons alone, as browsers draw pinned tabs, a window whose tabs were pinned in tab-focused showed no
  titles at all in project-focused.)
- **Closing on quit** is the layout's at the time: project-focused keeps every tab; tab-focused keeps the pinned ones
  (§5.4).
- **The scope selector, the sidebar's items and the item rail** (0.44.0's sidebar) go. Their jobs move to the
  chevron (project-focused) and to the chooser and the pinned tabs (tab-focused).

## 8. To settle with Hakan

1. **The default layout:** project-focused, as IN-9 reads, or tab-focused for new users?
2. **A card's click in tab-focused:** the task's page in place (§5.2, the browser's way), or a new open tab?
3. **Grouping:** one Open section, or open tabs grouped by project (a color mark only, as drawn, or a heading each)?
4. **Project-focused's pinned tabs:** settled: no pinning in project-focused; tab-focused's pinned tabs show there
   as ordinary tabs (§4, §7).
5. **Coming back after a quit** with no pinned tab: New Tab, or All projects' Overview?

## 9. Tasks it would become

1. **The layout setting** (Settings ▸ Appearance), kept with the app's settings, applied at once.
2. **Project-focused in the app:** the webapp's header and item tabs in each tab, + on All projects; the scope
   selector and the sidebar removed from this layout.
3. **The task's page** (`/projects/<id>/tasks/<key>`): the details panel's parts at the page's width, its address in
   `lib/address.ts`, `PAGE_PATH` and the API doc §2.7.
4. **The document's page** (`/projects/<id>/documents/<path>`): the viewer's parts at the page's width.
5. **Tab-focused's sidebar:** New Tab, Pinned and Open, the rows, drag between sections, the right-click items, the
   rail when hidden.
6. **Pinning, and open tabs closing on quit:** a tab's `pinned`, the kept windows holding only pinned tabs in
   tab-focused; in project-focused, no pinning (§4).
7. **Tab-focused's clicks:** a card, a document link and a review link open pages in the tab.

Each with its unit tests and e2e specs (both layouts, WebKit for the sidebar's layout), review async.
