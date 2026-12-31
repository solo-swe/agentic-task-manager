# Regular tabs in the zoom shell, the screens' own controls out of the title bar

ATM-1444, from Hakan trying the zoom shell (ATM-1411): its pins in the crumb bar and its stack of open tabs are a tab
system of our own, which users have to learn. Use the tabs everyone knows from a browser, with pinning, in the title
bar. That needs the title bar free, so this reviews what every screen puts there today, at every zoom level, and gives
each a place outside it. Implemented after Hakan's review; the proposed tasks are in §9.

Read with [the zoom shell's design](zoom-shell-design.md) (its levels and crumbs), ATM-1443 (search, Filters and the
counts only where they apply) and [the tab-focused layout](tab-focused-layout-design.md) (the tabs' model, kept).

## 1. Why

- **Two kinds of tab where users expect one.** A pinned item is a crumb-bar pin; an open tab is a row in a ▾ menu at the
  bar's right end. Neither looks like a tab, and the open ones are out of sight: a user doesn't see they have five.
- **The title bar is the screens'.** A review's page puts its title, its state and six controls there; a task's page
  its title and actions; the task views their search, counts and charts. A tab strip has no room left.
- **The model is already a browser's.** `AppTab` has an address, its own history and `pinned`; ⌘W, reopen closed tab
  and next tab are menu actions already. Only the strip is missing.

## 2. What the title bar carries today

Under the zoom shell, in the app (`AppTitleBar.svelte`, the page's parts through `title-bar.svelte.ts`):

| Screen | In the title bar | In the sub-title bar |
|---|---|---|
| Every screen | the menus (Windows, Linux), Back and Forward, the tab's icon and title, ⋯, the window's buttons | the crumbs, the pins, the project switcher (docked), the open tabs ▾, the queue's count and walk |
| Workspaces, a workspace, a project's level, All projects' level | nothing of their own; a task view's search, Filters, counts and charts left over from the last view (ATM-1443) | as every screen |
| Kanban, List, Graph, Inbox | the search, Filters, "N tasks across M sprints · K in the backlog" with "N archived" and a needs-you chip, the Progress and Activity pills | as every screen |
| Code Reviews, Documents | their list's search | as every screen |
| All projects' Board and List | its search, "N projects", every project's activity | as every screen |
| A task's page | its head row, in the title's place: its key and name, Move, Comment, Edit | as every screen |
| A review's page | its head row, in the title's place: ← Code Reviews, its reference and title, where it stands (one icon), its tasks, what's new, Poke, Reopen, Request changes, Approve ▾, More (close, skip) | as every screen, and the file in view with its tree (ATM-1422) |
| A document's page | its title row | as every screen |

```wireframe {alt="Today: a review's page in the app, its whole head row in the title bar, the pins and the tabs stack in the bar under it"}
window "atm" device=desktop:
  header:
    row justify=between:
      row:
        button "‹" id=back
        button "›"
        button "← Code Reviews"
        text "CR-612 Store-switch tests" bold id=title
        icon name="circle-dot"
        button "🔔"
        button "Request changes"
        button "Approve ▾" primary id=decisions
        button "More ▾"
      button "⋯"
  panel:
    row justify=between:
      text "atm › atm › Code Reviews › CR-612 › store-switch.test.mjs ▾"
      row:
        button "CR-598" id=pins
        button "＋ Pin"
        button "≡ 3" id=stack
        text "Needs you 2"
  panel:
    text "The review's summary, rounds and diff"
annotation "The review's own controls fill the title bar" target="decisions" position=bottom
annotation "Pins: a tab of their own kind, in the crumb bar" target="pins" position=bottom
annotation "The open tabs, out of sight behind a menu" target="stack" position=bottom
```

## 3. The proposal: three rows and the footer

```mermaid
flowchart TB
  subgraph R1["Row 1 · the tab strip (the window's title bar)"]
    direction LR
    M["window controls / menus"] --> P["pinned tabs (icons)"] --> T["tabs: icon, title, ×"] --> N["+"] --> L["all tabs ▾"]
  end
  subgraph R2["Row 2 · the toolbar (the window's, for the tab shown)"]
    direction LR
    H["‹ ›"] --> C["crumbs, the view's siblings ▾"] --> Q["needs you · the queue's walk"] --> S["project switcher"] --> D["⋯"]
  end
  subgraph R3["Row 3 · the screen's header (in the page, scrolls with it or sticks at its top)"]
    direction LR
    X["the screen's title and actions: a review's decisions, a task's Edit, a view's search and Filters"]
  end
  subgraph F["Footer"]
    direction LR
    Y["the counts of a task view · the sync line · the version"]
  end
  R1 --> R2 --> R3 --> F
```

- **Row 1, the tab strip**, is the window's title bar: tabs and nothing of any screen's. Its free space still drags
  the window.
- **Row 2, the toolbar**, is what a browser's address row is: Back and Forward, then the crumbs (where you are, the
  address), then what is the window's across screens: the one needs-you count and the queue's walk (ATM-1411), the
  project switcher when docked, ⋯.
- **Row 3, the screen's header**, is the page's own, in the page: what applies to this screen alone. The rule of
  ATM-1443 decides what a screen shows; this decides where.
- **The footer** carries what is said of the whole view (its counts), beside the sync line.

## 4. The screens, one by one

| Screen | Row 3, its header | Notes |
|---|---|---|
| Workspaces, a workspace's page | none: the cards are the page | New workspace and Edit workspace stay in the page's head, as now |
| A project's level, All projects' level | none: the tiles are the page | |
| Kanban, List, Graph, Inbox | the sprint bar: the sprint ▾, its facts, the board's options, then search, Filters and the Progress and Activity pills at its end | the counts to the footer (ATM-1443) |
| Code Reviews | its toolbar: the search, the status chips, author, reviewer, task, branch | its search moves into the row it already has |
| Documents | its toolbar: the search | |
| Progress, Agents, Timeline | their own controls, as now | no search, no Filters |
| All projects' Board and List | the board's bar: search, Filters, the activity | "N projects" to the footer |
| A task's page | its head: key and name, Move, Comment, Edit | sticks at the page's top while it scrolls |
| A review's page | its head: reference and title, where it stands, its tasks, what's new, Poke, Reopen, Request changes, Approve ▾, More | sticks at the page's top; ← Code Reviews goes, the crumbs and Back do that; the file crumb stays in row 2 |
| A document's page | its head: its title and actions | sticks at the page's top |

```wireframe {alt="Proposed: a Kanban, with the tabs in the title bar, the toolbar under them, and the board's own bar in the page"}
window "atm" device=desktop:
  header:
    tabs:
      tab "◆" id=pin
      tab "Kanban · atm" active
      tab "CR-612"
      tab "Workspaces"
      tab "＋"
  panel:
    row justify=between:
      row:
        button "‹"
        button "›"
        text "atm › atm › Kanban ▾" id=crumbs
      row:
        text "Needs you 2"
        button "⋯"
  panel:
    row justify=between:
      row:
        combo "Sprint" value="simpler UI-round2"
        text "12 of 20 done" muted
      row:
        input placeholder="Search tasks" id=search
        button "Filters"
        button "Progress"
        button "Activity"
  panel:
    grid cols=4 rows=1:
      cell "To Do" row=1 col=1
      cell "In Progress" row=1 col=2
      cell "In Review" row=1 col=3
      cell "Done" row=1 col=4
  footer:
    row justify=between:
      text "20 tasks across 3 sprints · 4 in the backlog" muted id=counts
      text "● Up to date · v0.54.0" muted
annotation "A pinned tab: its icon alone, first, no ×" target="pin" position=bottom
annotation "The crumbs where a browser has the address" target="crumbs" position=bottom
annotation "Search and Filters in the board's own bar (ATM-1443)" target="search" position=left
annotation "The view's counts in the footer" target="counts" position=top
```

```wireframe {alt="Proposed: a review's page, its head in the page under the toolbar, sticking at the top as the diff scrolls"}
window "atm" device=desktop:
  header:
    tabs:
      tab "◆"
      tab "Kanban · atm"
      tab "CR-612" active
      tab "＋"
  panel:
    row justify=between:
      row:
        button "‹"
        button "›"
        text "atm › atm › Code Reviews › CR-612 › store-switch.test.mjs ▾"
      row:
        text "Needs you 2"
        button "⋯"
  panel:
    row justify=between:
      row:
        text "CR-612 Store-switch tests" bold
        icon name="circle-dot"
        text "ATM-1434" muted
      row:
        button "🔔"
        button "Request changes"
        button "Approve ▾" primary id=approve
        button "More ▾"
  panel:
    tabs:
      tab "Summary"
      tab "Diffs" active
      tab "Comments"
    text "The round's diff"
annotation "The review's head: in the page, sticking at its top" target="approve" position=bottom
```

```wireframe {alt="Proposed: a task's page, its head in the page"}
window "atm" device=desktop:
  header:
    tabs:
      tab "Kanban · atm"
      tab "ATM-1434" active
      tab "＋"
  panel:
    row:
      button "‹"
      button "›"
      text "atm › atm › Kanban › ATM-1434"
  panel:
    row justify=between:
      text "ATM-1434 Scenario tests: no data lost" bold
      row:
        button "Move ▾"
        button "Comment"
        button "Edit"
  panel:
    text "Its chips, description, notes and conversation"
```

## 5. The tabs

**What a tab shows**: the icon of its level or view, the name of its deepest place (the last crumb: "Kanban · atm",
"CR-612", "Workspaces"), the full crumbs on hover, × on hover and on the tab shown. A pinned tab shows its icon alone.

| Doing | How | What happens |
|---|---|---|
| Open a tab | ⌘T or +; ⌘-click or a middle-click on a link; "Open in new tab" in a link's menu | a new tab after the one shown: + and ⌘T on the top zoom level (Workspaces), a link on its target |
| Go somewhere | any link, crumb, tile, card | in the tab shown, with its own Back and Forward |
| Close | ×, a middle-click on the tab, ⌘W | the tab to its right is shown (else to its left); the last tab closing closes the window, as a browser's does |
| Reopen | ⌘⇧T, the tab menu | the last ten closed tabs, each with its history |
| Pin | the tab's menu, or dragged among the pinned | icon only, first, no ×, kept over a restart; following a link in it navigates it, as a browser's pinned tab |
| Reorder | drag | among the pinned or among the others |
| Quit and start again | | every tab comes back, in its order, the one shown shown, as a browser's do (Hakan, ATM-1461) |
| Switch | a click; ⌃Tab and ⌃⇧Tab; ⌘1 to ⌘8, ⌘9 the last | |
| Too many | | tabs narrow down to a least width, then the strip scrolls; all tabs ▾ lists them, with a filter |
| Its menu (right-click) | New tab to the right, Duplicate, Pin or Unpin, Close, Close other tabs, Close tabs to the right, Reopen closed tab | |

**One strip for the window**, nothing per workspace: a tab is a place in the zoom hierarchy, at any level and in any
workspace, and going to another workspace is going somewhere in the tab shown. Tabs per workspace
(`appTabs.perWorkspace`) aren't used under the zoom shell; something workspace-specific may come later.

```mermaid
flowchart TD
  A[A link is followed] --> B{⌘, middle button, or Open in new tab?}
  B -- yes --> C[a new tab after this one, on the link's target]
  B -- no --> D[this tab goes there, one Back step]
  E[+ or ⌘T] --> F[a new tab after this one, on Workspaces]
  G[× or ⌘W] --> H{the last tab?}
  H -- no --> I[close it; show its right neighbor, else its left]
  H -- yes --> J[the window closes]
  I --> K[kept in the reopen list, with its history]
```

```mermaid
stateDiagram-v2
  [*] --> Open: + ⌘T ⌘-click
  Open --> Pinned: Pin
  Pinned --> Open: Unpin
  Open --> Closed: × ⌘W
  Closed --> Open: ⌘⇧T
  Closed --> [*]: past the ten kept
```

```wireframe {alt="A tab's menu and the all-tabs list"}
window "atm" device=desktop:
  header:
    row justify=between:
      tabs:
        tab "◆"
        tab "Kanban · atm"
        tab "CR-612" active
        tab "＋"
      button "▾" id=all
  panel:
    row:
      list:
        item "New tab to the right"
        item "Duplicate"
        item "Pin"
        item "Close"
        item "Close other tabs"
        item "Close tabs to the right"
        item "Reopen closed tab"
      list:
        item "Kanban · atm"
        item "CR-612"
        item "Workspaces"
annotation "All tabs, with a filter, when the strip is full" target="all" position=bottom
```

**What leaves**: the crumb bar's pins (ATM-1416) and the open tabs ▾ (ATM-1423), both shown as the strip now; a
project's row (`home`, from the sidebar's layout) and frozen tabs aren't offered under the zoom shell (projects are
reached by the crumbs and the switcher; a pinned tab covers what freezing did). The data stays: a pin is a pinned tab
already, a frozen tab shows as pinned.

## 6. Each platform's window

| Where | Row 1 |
|---|---|
| macOS | the traffic lights at its left, then the tabs; its free space drags the window |
| Windows, atm's own title bar | the menus (≡) at its left, the tabs, the window's buttons at its right |
| Windows, the system's title bar (ATM-1026) | the system's bar above; row 1 is the menus (≡), which have no other place there, and the tabs; no window buttons, and the system's bar drags the window (Hakan, CR-666) |
| Linux | as Windows |
| A browser (the webapp) | none, nor rows 2 and 3: the webapp has no zoom shell (its layout is the app's only), the browser's own tabs are the tabs |

The window's height from the top of row 1 to the page grows by one row (row 2 is the sub-title bar of today, row 3
takes what the title bar had).

## 7. What changes in the code

- `AppTitleBar.svelte` splits in two: `TabStrip` (row 1) and `Toolbar` (row 2, today's sub-title bar with Back,
  Forward and ⋯ moved into it). `HistoryArrows` and `SettingsMenu` move with them.
- `title-bar.svelte.ts` and `InTitleBar` aren't used under the zoom shell: a review's, a task's and a document's head
  render in their page (their `titleHost` left unset), sticking at its top. They stay for the sidebar's layout until it
  retires.
- `CrumbPins.svelte` and `OpenTabsMenu.svelte` go.
- The tabs' model (`app-tabs.svelte.ts`) gets their order, the reopen list's ten, the pinned tab navigating in place,
  the last tab closing the window, and one strip for every workspace under the zoom shell; the menu actions get new tab, the tab numbers and ⌃Tab.
- `Header.svelte`'s `lead`, `summary` and `trail` move to the screens (ATM-1443).

## 8. Tests

- Unit: the tabs' model (open after, close and the neighbor shown, the last tab, reopen's ten with their history,
  pinned first and kept, reorder within each group, ⌘1 to ⌘9).
- Component: the strip (pinned icons, × on hover, the overflow and its list, the menu), the toolbar, the review's,
  task's and document's heads in their pages.
- e2e: a tab opened by ⌘-click and closed by ⌘W, then reopened with its history; pin and unpin; drag to reorder
  (`@webkit`); a review approved from its head in the page; nothing of a screen's in row 1 on every screen; the
  pins and the stack gone.
- The screenshots of each row, on each platform's look.

## 9. Proposed tasks, in order

1. **The tabs' model**: order, pinning, the reopen list, the last tab, the keys' actions (unit-tested).
2. **The tab strip** in row 1: tabs, pinned icons, +, ×, the overflow and all tabs ▾, drag to reorder, the tab's
   menu, middle-click; each platform's window controls beside it.
3. **The toolbar** in row 2: Back and Forward, the crumbs and the view's siblings, the needs-you count and the queue's
   walk, the project switcher, ⋯, moved from the title and sub-title bars.
4. **A review's head in its page**, sticking at its top; ← Code Reviews gone under the zoom shell. The reviews' e2e
   specs follow.
5. **A task's and a document's head in their pages**, sticking at the top.
6. **ATM-1443** (already a task): search, Filters, the counts and the pills on the screens they apply to, in row 3
   and the footer.
7. **The pins and the open tabs ▾ retired**; pins and frozen tabs shown as pinned tabs.
8. **Keys and menus**: ⌘T, ⌘W, ⌘⇧T, ⌘1 to ⌘9, ⌃Tab and ⌃⇧Tab, in the File and Window menus and Settings ▸ Keys.
9. **Each platform's window**: macOS, Windows with its own and the system's title bar, Linux; tried in the Windows VM.
10. **The e2e flows and the screenshots** of §8.

Tasks 1 and 4 to 6 don't depend on each other; 2 needs 1; 3 needs 2's row to leave; 7 follows 2; 8 follows 1; 9
follows 2 and 3; 10 comes last.

## 10. The questions, decided in review (CR-638)

1. ~~**The last tab closed**~~: decided, the window closes, as a browser's does.
2. ~~**Tabs per workspace**~~: decided, one strip of simple tabs, nothing per workspace for now.
3. ~~**A pinned tab following a link**~~: decided, everything navigates in place under the zoom shell, a pinned tab
   too, unless ⌘-clicked (or middle-clicked), which opens a new tab.
4. ~~**+ opens**~~: decided, the top zoom level, Workspaces (with a single project, that project's level, as the
   first run shows it).
