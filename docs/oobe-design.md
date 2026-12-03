# The first run: a welcome and a guided tour (ATM-882)

What a user meets the first time they open atm, the app or the dashboard in a browser, and a short tour of the real
UI that they can skip, pick up again, and take again from Help. It builds on the Help's topics
([help-overhaul-design.md](help-overhaul-design.md)): each step can link to the topic that says more.

## 1. The first run

What shows depends on what atm already knows:

| atm knows | The app | A browser |
|---|---|---|
| No project | the **welcome** (below) | the welcome, without *Add a folder* |
| One or more projects, first time this app or browser | the page as now, and the **tour card** | the same |
| A user who used it before this version (prefs already kept) | nothing new; What's new says where the tour is | the same |

**The welcome** replaces today's *No projects yet* note (`LandingPage.svelte`):

```
┌──────────────────────────────────────────────────────────┐
│                     [atm logo]                           │
│               Welcome to atm                             │
│  Your agents' tasks, reviews and progress, in one place. │
│                                                          │
│  1  Add a project                                        │
│     [ Add a folder… ]   (app: set up as a project there) │
│     or in a terminal, in the project:  /atm-create-tasks │
│                                                          │
│  2  Connect your agents          [ Connect… ]            │
│     (Connect your agents: atm agents install)            │
│                                                          │
│  3  Pick a layout  (app only)                            │
│     ( ) Project-focused   ( ) Tab-focused                │
│     [small picture of each]                              │
│                                                          │
│  Help explains it all  ·  Take the tour once a project   │
│  is in                                                   │
└──────────────────────────────────────────────────────────┘
```

- *Add a folder…* is the Workspaces screen's **Add project…** (a folder, set up as a project after you confirm);
  *Connect…* opens Connect your agents; the layout choice is Settings ▸ Layout's, applied at once. Each step shows as
  done once it is (a project in, the skills installed, a layout picked) and stays changeable.
- The page updates as soon as the first project arrives (it already follows `api/projects`), then offers the tour.

## 2. The tour

**The tour card**, once there is a project, at the page's bottom-right corner, never over the page's work:

```
┌ Take a short tour? ─────────────── × ┐
│ Six steps through the real thing,    │
│ about a minute.                      │
│              [ Not now ]  [ Start ]  │
└──────────────────────────────────────┘
```

*Not now* and × put it away for good: **Help ▸ Take the tour** (and the app's Help menu) start it any time.

**A step** points at the real control, which stays usable, and dims the rest:

```
         ┌───────────────┐
         │  New Tab      │ ◀── the control, outlined, the rest dimmed
         └───────────────┘
            ▲
┌ 1 of 6 · New Tab ────────────────── × ┐
│ Open a project's board, its reviews   │
│ or its inbox in a tab of its own.     │
│ More: The app ▸ layouts and tabs      │
│        [ Back ]  [ Skip tour ] [ Next ]│
└───────────────────────────────────────┘
```

**The steps**, one path per layout, each step pointing at what that layout has:

| | Tab-focused (app) | Project-focused (app) | A browser |
|---|---|---|---|
| 1 | New Tab | the tab strip and **+** | the project chooser |
| 2 | a project's pages (sidebar rows) | the project's page tabs | the page tabs |
| 3 | the board and a card | the same | the same |
| 4 | a task's details (opens the first card) | the same | the same |
| 5 | **N need you** and Code Reviews | the same | the same |
| 6 | the workspaces at the sidebar's bottom | the Workspaces menu (no control to point at: the step says where) | Help (the browser has no workspaces menu) |
| last | Help, *Take the tour again* is there | the same | the same |

- A step whose control isn't there (a project with no tasks yet, say) is passed over, never shown pointing at nothing.
- A step that opens something (a task's details) closes it when the tour moves on or ends.
- **Kept:** the step reached is kept, so a tour left (closed, the app quit) starts again there from Help, which says
  *Continue the tour (step 4 of 6)*.

**New versions:** each step says the version it came in. When a version adds steps, a returning user who finished the
tour is offered only those (*2 new things in the tour*), from the same card; What's new keeps telling the rest.

## 3. Where it is kept

The prefs atm already keeps per app and per browser (`lib/prefs.ts`, where Settings ▸ Layout is kept):
`tour: { offered, step, done, version }`. Nothing on the server or in a project: it is about this person on this
machine. A user who already has prefs from an earlier version counts as having been offered the tour (§1).

## 4. Accessibility

- A step is a non-modal dialog (`role="dialog"`, labeled by its title); focus moves to it, Tab moves among its buttons
  and the control it points at, Escape ends the tour (kept where it was), and focus goes back where it was.
- The dimming is decoration (`aria-hidden`); the step's text names the control, so it reads without the picture.
- With reduced motion, the outline and the step move without animating; the step never scrolls the page smoothly.
- The welcome is a page, not a dialog: headings and buttons, in reading order.

## 5. No new dependency

The step is Bits UI's popover, anchored to the control (`customAnchor`), so it follows it as the window resizes; the
outline is an element positioned over the control's box. Tour libraries (Shepherd, Driver.js) would do the same in
more code, with their own styles to undo.

## 6. Tasks

1. **The welcome:** the page for no project, its three steps and their done marks, in the app and the browser.
   Tests: component tests per state; e2e from no project to one (the fixture's `noProjects()` then a project).
2. **The tour's frame:** the card, a step (popover, outline, focus, Escape, reduced motion), the prefs, *Take the
   tour* and *Continue* in Help and the app's menu. Tests: component tests of the frame; the prefs' states.
3. **The three paths:** the steps for each layout and the browser, skipping a step without its control, closing what
   a step opened. Tests: e2e through each path, skipping, leaving and resuming (`@webkit` for the app's).
4. **New steps in a version:** the offer of only what is new. Tests: the prefs with an older version.
