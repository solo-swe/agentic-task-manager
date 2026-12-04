# The Help, overhauled: topics, images and more content (ATM-881)

The in-app Help is one Markdown file, [docs/help.md](help.md), embedded in the single-file page (`build/help.ts`) and
rendered by CompMD in a scrolling dialog (`HelpDialog.svelte`). It has grown to 16 sections and a row of jump links,
with no images, and leaves out much of what atm does now (code reviews in depth, the Inbox, Analysis, Settings, the
keyboard, the app's menus). This design makes it a set of topics a reader moves between, with pictures, search, and
links to it from the controls it explains.

## 1. Structure: topics in the Help dialog

**The Help stays a dialog**, as About and What's new are: it is the whole app's, opened over any tab, and dialogs are
not in the address (`lib/dialogs.ts`, ATM-697). It becomes wider (the document viewer's width) and two-paned:

```
┌ Help ─────────────────────────────────────────────── × ┐
│ [Search the Help…        ]  │  Workspaces               │
│                             │                           │
│  Getting started            │  A workspace is a set of  │
│  Projects and workspaces  ◀ │  projects you look at…    │
│  The app: layouts and tabs  │  [picture]                │
│  Tasks and their details    │  ## Switching             │
│  The board, list and graph  │  …                        │
│  Code reviews               │                           │
│  …                          │  ‹ Projects   Layouts ›   │
└─────────────────────────────┴───────────────────────────┘
```

- **Topics, one shown at a time:** the list on the left (a sheet's list at phone width, over the text), the topic on
  the right with its own scroll, *previous* and *next* at its end. The topic shown and its place are kept while the
  dialog is closed and opened again in the session.
- **One file a topic**, `docs/help/<topic>.md`, its first line the topic's title (`# Workspaces`), its order a list in
  `docs/help/index.md`. `build/help.ts` embeds them all, as today's one file: the text is small (today's is 20 KB).
- **Opened at a place:** `dashboard.openHelp('workspaces#switching')` opens the topic at a heading. Links between
  topics are ordinary Markdown links (`[layouts](layouts.md#tab-focused)`), which the dialog follows in place.

*Considered:* a page of its own (`/help/<topic>`), in the address. It would take the tab's place for what is a look
aside, and a dialog already gives the app's menus and the `?` buttons one place to open it. A table of contents beside
one long scroll was the other: it keeps the length that makes today's Help hard to read.

## 2. Topics and content

What a user does, in their words, not how atm works; commands only where the command line is the way to do it. Each
topic starts with what it is for in a sentence.

| Topic | From today's Help | New |
|---|---|---|
| Getting started | the opening lines | installing, `atm agents install`, the first project, the first loop |
| Projects and workspaces | Your projects, Workspaces | |
| The app: layouts and tabs | Layouts and tabs in the app | the app's menus, its updates |
| The views | The top bar, Views | the Overview in depth, the Timeline |
| Tasks and their details | Statuses, Waiting on you, Priorities, Task keys, The task details | |
| Sprints and the backlog | (in Priorities, a line) | a sprint's goal, release and due date; planning one and closing it with an agent (`/atm-plan-sprint`, `/atm-close-sprint`); carried tasks; the backlog; the Overview's sprints and the forecast |
| Task dependencies | (in The task details, a line) | what a task waits for and what waits for it, across projects (`LFB-5` on `ATM-978`); To Do's *ready* and *next*; the Dependencies view |
| The Omniboard | (All projects, a line) | every project's tasks on one board and list, its filters, a project's chip on each card, opening a task in its project |
| Filters and search | Filters and search (each tab's own since 0.48.0) | |
| Code reviews | (one line today) | the list, a review's tabs, comments and replies, drafts and Submit review, Poke, rounds, live reviews, what the agent hears |
| The Inbox | (one line today) | noting things, triage, items from another project, questions on an item |
| Analysis | (one line today) | Progress and the burndown, Agents and its lanes |
| Documents | Documents | the Documents page |
| Settings and appearance | (in The top bar) | every setting, themes, document styles |
| Keyboard | (scattered) | every shortcut, by place |
| Agents and the skills | The skills, Running agents in parallel | what an agent is allowed, claims |
| Releases and the archive | Workflows and stages, The archive | |
| Writing task text | (in The task details) | CompMD's Markdown, diagrams, references |

## 3. Pictures

Two kinds, each where it reads best:

- **Diagrams** of how things relate (a task's statuses, the review's rounds, workspaces and tabs): Mermaid in the
  topic's text, as task text has them. CompMD draws them in light or dark with the theme, they cost a few lines of
  text, and they never go stale with the UI.
- **Screenshots** of the main places (each layout, the board, a review's diffs, the Workspaces screen, New Tab, the
  Inbox): one in light and one in dark, the dialog showing the one for the theme.

**Where screenshots come from:** a Playwright spec, `help-images.spec.ts`, beside `visual.spec.ts`, that opens the
e2e fixture's pages and captures each at a fixed size. It runs in the same pinned container (`test:e2e:visual:update`
makes them too), so they are made where the screenshots are and regenerated with them in each sprint's release task;
a page that changed shows in that task's diff. They are WebP, at most 1200 px wide.

**How they reach the page:** not inside the single file. Today's page is 1.34 MB; ten pictures in two themes would add
more than that, for everyone, to show a dialog few open. Instead:

- they go into `dist/assets/help/`, which atm embeds as it does CompMD's runtime, and `atm serve` serves under
  `/assets/help/<name>.webp`; the app serves its built `dist/` the same way;
- the Help's CompMD is given `localImage`, as the document viewer is, mapping `![…](images/board-light.webp)` to that
  address, so a picture loads only when its topic is shown;
- `/assets/` serves `.js`, `.wasm` and `.html` today (`crates/atm-api/src/assets.rs`): it takes `.webp` too, under its
  one policy (`nosniff`, plain path segments). That is a change to an entry point: `docs/security-architecture.md`
  I11 and I13 say so in the same task.

**Budget:** at most 80 KB a picture and 1.5 MB in all, checked by a unit test over `dist/assets/help/` as the page's
size is watched; the single file grows only by the topics' text and the new dialog.

## 4. Search

A box above the topics: it matches the topics' titles, headings and text as you type (case and accents ignored, as the
review search does, `lib/find.ts`), and lists matches by topic with the heading and a line around the match; Enter or a
click opens the topic there, the match marked. All in the page: the text is already in it.

## 5. Help from where you are

- **`?` beside a control** (`HelpLink.svelte`: a small round button, its tooltip *Help on …*) opens the Help at the
  topic and heading that explain it. First: the Workspaces screen, Settings ▸ Layout, the filter bar, Submit review,
  the Inbox's box, the Analysis tabs. A check (`help-links.test.ts`) fails on a link to a topic or heading that doesn't
  exist.
- **The app's Help menu** lists the topics, each opening the Help there.
- **The hints** (ATM-793) can point to a topic the same way.

## 6. Tasks

The build, in this order (each with its own tests, as each says):

1. **Topics in the dialog:** split `docs/help.md` into `docs/help/`, the index, `build/help.ts` embedding them, the
   two-paned dialog, previous and next, `openHelp(topic#heading)`, links between topics. The content moved as it is.
   Tests: the build's topics, the dialog's list and links, every topic's links and headings resolve; e2e at phone
   width.
2. **Search in the Help.** Tests: matching, the results, opening at a match.
3. **`?` links and the app's Help menu.** Tests: `help-links.test.ts`, the menu's items.
4. **Pictures:** `help-images.spec.ts`, `/assets/help/`, `.webp` on `/assets/`, `localImage` in the Help, the size
   check, the security doc. Tests: atm-api's assets tests for `.webp`, the size check, e2e: a topic's picture loads, in
   both themes.
5. **The new content**, a topic or two a task: Code reviews; the Inbox and Analysis; Sprints and the backlog, and
   Task dependencies; the Omniboard; Settings and the Keyboard; Getting started; the rest. Each with its diagrams and pictures.
