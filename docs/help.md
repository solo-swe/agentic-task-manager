This dashboard shows the tasks of every project you use atm in, from each project's
`.agentic-task-manager/tasks.json`, live: in the atm app it follows each change as it happens, and in a browser it
reloads every 5 seconds while agents work through the tasks (and does nothing when nothing changed). It only reads the
files; agents and the `atm` command change them.

Jump to: [your projects](#your-projects), [workspaces](#workspaces),
[projects on another machine](#projects-on-another-machine), [the sidebar and tabs in the app](#the-sidebar-and-tabs-in-the-app),
[the views](#views),
[filters and search](#filters-and-search),
[statuses](#statuses-and-kinds), [waiting on you](#waiting-on-you), [priorities and labels](#priorities-and-labels),
[the task details](#the-task-details), [documents](#documents), [workflows and stages](#workflows-and-stages),
[the archive](#the-archive),
[the skills](#the-skills), [agents in parallel](#running-agents-in-parallel).

## Your projects

- **Choosing a project:** in the app, a row of the sidebar's **Projects** section (below). In a browser, the chevron
  next to the title: it lists the workspace's projects in the same order, then **All Projects**, then **Configure
  Workspaces…**. A badge counts what waits for you in each.
- **All Projects** (after the projects, when the workspace has more than one) opens on its **Overview**, a card per
  project: its progress, the sprint it is in, the agents at work, what needs you and when it last moved. Click a card
  to open the project, or its "need you" to see those tasks on its board. **Hide inactive projects** hides projects
  with nothing open and nothing done in the last two weeks.
- A project appears here once atm has run in it. Projects are grouped in **workspaces** (below).
- Updating atm (with Homebrew, or the app's own update) updates this dashboard: when a new version is ready, a line at
  the bottom says so (_atm 0.48.0 is ready_). **Update** reloads the page, or in the app installs the new version and
  restarts; **What's new** shows what changed; × puts it off.

## Workspaces

A workspace is a set of projects you look at together, such as _Work_ and _Home_, each with its own icon and color.
**default** is always there and can't be deleted; a project can be in several workspaces. The Projects section, All
Projects and search cover the workspace shown.

- **Switching:** in the atm app, the **Workspaces** menu, or the icons at the sidebar's bottom: click one, or swipe
  sideways with two fingers on the sidebar; hover one to see what waits for you there. With the sidebar hidden, its
  rail shows the current workspace's icon. In a browser, **Configure Workspaces…** in the project chooser.
- **Each workspace keeps its own tabs** in the app: switching shows the other workspace's projects, and its pinned and
  open tabs as you left them, and closes nothing. Pinned tabs belong to the workspace, so every window shows the same
  ones; open tabs belong to the window.
- **The Workspaces screen** lists every workspace and shows the selected one. Open it from the Workspaces menu,
  **Workspaces…** in the **⋯** menu, **+** after the sidebar's icons (a new workspace) or the
  right-click on an icon (**Edit**, **Move left / right**, **Delete**). There you can:
  - make a new workspace: its name, then the icon and color it suggests, or your own from its grid of icons;
  - rename it, change its icon and color, and drag the list to change the order the switcher shows;
  - **Add project…**: one atm knows already, or, in the app, a folder (set up as a project there if it has none,
    after you confirm), or another machine's projects: **From another machine…** adds a machine reached over SSH,
    then you choose its projects (or all of a workspace there, now and later); a machine added before is listed
    under it. Don't see your project? Run `atm db migrate` once in its folder on that machine: atm there lists only
    the projects it has met (`atm db init` for a folder with no tasks yet). The app doesn't create projects on
    another machine;
  - **Remove** a project from the workspace (its tabs there close), or, in the app, **Remove missing projects** (those
    whose folder is gone);
  - **Delete** a workspace (not default): its tabs close. Removing and deleting never touch a project's folder or tasks,
    nor the other workspaces it is in;
  - in the app, see your **machines** under the workspaces: each one's connection, the atm version and platform there,
    and the workspaces that list its projects. **Reconnect** connects again now, **Rename** changes what you call it,
    and **Remove machine** removes it and its projects from your workspaces at once. Nothing on the machine changes,
    so adding it back is one step. corridor, which connects the app to it, keeps its bridge there in
    `~/.local/share/corridor/`; delete that folder on the machine if you want it gone (other apps using corridor
    share it).
- **A project's right-click** in the app (on its row in Projects, on All Projects' cards and on a project's tab):
  **Add to workspace ▸**, **Move to workspace ▸** and **Remove from <workspace>…**.
- **On the command line:** `atm workspace create`, `edit` (name, icon and color), `move`, `add-project`,
  `remove-project`, `projects` and `prune`.

## Projects on another machine

In the app, a workspace can list projects from another machine you reach over SSH, such as a build box or a server:
added with **From another machine…** (above).

- **What the machine needs:** `ssh <machine>` logging in without a password (an SSH key; the app uses your ssh setup,
  `~/.ssh/config` too), and atm installed there, at a version close to the app's, running as a service:
  `atm service start` on the machine, or `atm service install` once, so it starts at login. The app connects through
  it, over SSH, as your user there; nothing of the machine's is saved on your computer but its name and address.
- **When adding one fails,** the app says which step did: the machine not found (check its name, or its `Host` entry),
  the connection refused or not answered (is it on, on your network, with ssh on that port?), the login refused (set
  up a key), atm not running there (install it and start its service), or atm's versions too far apart (update the
  side it names).
- **They show with their machine:** _ATM @ build-box_ wherever the project's name shows, and grouped by machine on the
  Workspaces screen. A link to one carries the machine (`/projects/ATM@build-box/…`).
- **They work as your own do:** their pages, changes from agents there as they happen, and what you write (comments,
  reviews, decisions) saved on the machine. **Copy path on <machine>** stands in for opening its folder.
- **When the machine can't be reached,** its projects show what was last seen, dimmed and read-only, with when the
  app tries again and **Retry now**. Something you were saving as the connection dropped may not have been saved:
  the app says so and reloads.
- **On the command line:** `atm machine list`, `add`, `projects`, `rename` and `remove`, and
  `atm workspace add-project --machine`.

## The sidebar and tabs in the app

The atm app keeps a sidebar, the window's full height, and gives the page the rest. A browser shows the same pages
without the sidebar: its chevron menu lists the projects, and the browser's own tabs are its tabs.

- **Projects** comes first: a row per project in the workspace, in your order, then **All Projects**, set apart,
  when the workspace has more than one. Clicking a row shows that project with your tabs (below), on the tab it was last
  on. ⌘1 to ⌘8 (Ctrl elsewhere) select the sidebar's entries in order, the rows first, then Pinned and Open; ⌘9 the
  last one. Hold ⌘ (Ctrl) a moment to see each entry's number. A row is always there: ⌘W leaves it, blinking its
  number. Drag it, or press ⌥↑ and ⌥↓ on it, to change the
  order; its badge counts what waits for you in that project. Projects from another machine come after yours,
  under a header per machine, and move only among that machine's rows.
- **A row keeps its project:** a link in its pages to a task, a review, a document or another project opens in a new
  tab under **Open**, shown at once, and the row stays where it was. Moving between its tabs, its filters and search,
  a popup, all stay in the row. A card's click opens the task's page as a new tab, or goes to it when it is open.
- **Pinned** tabs come next, then the **Open** ones. Drag a row to reorder it, or between the two to pin or unpin it;
  × closes one. Open tabs close when the app quits; pinned ones come back.
- **Freeze a tab** in Pinned or Open to keep it as it is, as a project's row is: click the snowflake beside it (shown
  on hover), or right-click ▸ Freeze.
- **The title bar** carries the tab's search, counts and actions, so the page starts right under it. A task and a
  document open as pages of their own in the tab; Back returns to where you were.
- **Hidden** (the sidebar button, or View ▸ Show Sidebar), the sidebar leaves a thin rail of icons, each where its row
  is (a project's logo, or its key in its color; **P** and **O** for Pinned and Open); point at it to see the whole
  sidebar over the page, every row right over its icon.
- At the sidebar's bottom, the **workspaces** (above).

And:

- **A project's tabs** are the row along the top of its page: **Kanban** at first, and whichever others you turn on in
  **Settings ▸ Header and tabs**, in your order (the views, below). With only one tab there is no tab bar: the page
  starts right under the header. A link to a tab you haven't turned on still opens it, at the end of the row, with
  **Add to my tabs** beside it. ⌥⌘1 to ⌥⌘9 (Ctrl+Shift+1 to Ctrl+Shift+9 on Windows and Linux) go to the tabs in
  their order, in the app and in a browser; hold ⌥⌘ (Ctrl+Shift) a moment to see their numbers. View lists them all.
- **On Windows and Linux** Ctrl+F4 also closes a tab, and Ctrl+PageDown and Ctrl+PageUp step through them, as
  Ctrl+Tab and Ctrl+Shift+Tab do.
- **A tab's title** says its project and page, such as _ATM - Kanban_ or _All - Code Reviews_; a review or a document
  open in it names itself (_ATM - CR-134_).
- **Each tab keeps its own history:** a link opens in the same tab, and Back and Forward (the arrows in the title bar,
  ⌘[ and ⌘]) walk that tab's pages. ⌘-click opens a link in a new tab in the background; right-click offers Open in
  New Tab, Open in New Window and Copy Link.
- **Each workspace has its own tabs** (above).
- **Reopen a closed tab** with ⇧⌘T (File ▸ Reopen Closed Tab): the last one closed comes back where it was, with its
  history; again for the one before.

### Keys

**?** lists these anywhere a box you type in doesn't have the focus: the app's keys, then the page's own. On Windows
and Linux Ctrl takes ⌘'s place and Ctrl+Shift ⌥⌘'s, and the menus show each key as it is there. In a browser the
browser keeps ⌘1 to ⌘9, ⌘W and the other tab keys; the page has its tabs' keys, **q** and **?**. These are the
defaults: **Settings ▸ Keys** changes any of them, takes one away or resets it, and **?** lists the keys you set. Under the
zoom shell ⌘T, New Tab, opens Workspaces in a tab of its own, and the numbers are the project switcher's.

| Keys | Does |
|---|---|
| ⌘1 to ⌘8, ⌘9 | The sidebar’s entries in order; the last one |
| Hold ⌘ | The sidebar’s numbers |
| ⌥⌘1 to ⌥⌘9 | The project’s tabs in their order |
| Hold ⌥⌘ | The tab bar’s numbers |
| ⌘, | Settings |
| ⌘Q | Quit Agentic Task Manager |
| ⌘T | New Tab |
| ⌘N | New Window |
| ⌘W | Close Tab |
| ⇧⌘T | Reopen Closed Tab |
| ⌥⌘C | Copy Link to This Page |
| ⌘F | Find |
| ⌃⌘S | Show Sidebar |
| ⌥⌘F | Show Filters |
| ⌘R | Reload |
| ⌘[ | Back |
| ⌘] | Forward |
| ⇧⌘O | Projects Overview |
| ⌃Tab | Next Tab |
| ⌃⇧Tab | Previous Tab |
| ⇧⌘/ | Agentic Task Manager Help |
| q | Add to the inbox |
| ? | This list |

On a code review:

| Keys | Does |
|---|---|
| n, p | The next and previous change |
| c, Shift+C | The next and previous thread |
| ], [ | The next and previous file |
| v | The file at the top viewed |
| ⌘F | Find in the review |
| ⌘Enter | Post the comment or reply being written |
| ⌘B | The files sidebar, open or closed |
| ⌥⌘B | The threads sidebar, open or closed |
| ⌘+, ⌘−, ⌘0 | Zoom in, out, and back to 100% |

## The top bar

- **Progress** — the share of tasks done. Click it for the split by status, sprint and type.
- **Activity** — tasks completed over time. Click it for the details: completions by type, agents at work, time per
  task and idle stretches, for a period you choose.
- **N need you** — tasks waiting for your review or for your answer. Click it for the Kanban board.
- **Refresh** — in a browser, reload now; how often the dashboard reloads by itself is in **Settings ▸ General**. The
  app needs none: it shows each change as it happens.
- **⋯** — light, dark or system mode, then **Settings…** (⌘,), **Workspaces…**, **What's new** and **Help**.

## Settings

**Settings…** in the **⋯** menu (or ⌘,) opens every setting in one page, in the app a tab of its own; the search at
the top finds a setting by its name. Changes apply at once.

- **Look** — the mode, the board (cards, sticky notes or hand-drawn), the color theme, or your own colors for each
  mode, and the chips task cards show, each as text or as a color.
- **Documents** — how the document viewer shows a document: its style and text size, with a preview.
- **Header and tabs** — which tabs a project and All Projects show, in your order, and the header's Progress and
  Activity pills: hidden, as information, or as buttons that open their details.
- **Sidebar** — in the app, what the sidebar's rows and tabs show, with a preview: each project's color at its left
  edge, its key, its name or both, and its tabs either named after their project or grouped under a header per
  project.
- **Features** — turn off the parts of atm you don't use (the inbox, the timeline, the charts, workspaces…): their
  tabs, pills and menu items go. Nothing in your tasks changes, and agents work as before.
- **General** — the browser's auto-refresh, and **Notifications**: what counts as needing you (tasks in review, code
  reviews waiting on you, tasks blocked on you, tasks to do with you), whether all tasks count or the active sprint's
  only, and where the count shows (the app's icon, the title bar, a project's tab in the sidebar, a notification).
- **About** — atm's version, license and source.

Your choices are kept by atm, so they follow you to the app and every browser.

## Views

A project's views, each a tab of its own (turn them on and order them in **Settings ▸ Header and tabs**). A project
opens on its first tab, Kanban unless you move another before it:

- **Kanban** — a column per status. To Do shows which tasks are ready and which one the loop takes next. Group the
  board by sprint, or show skipped tasks, with the options above it.
- **Task List** — every task as a row, grouped and sorted as you choose.
- **Dependencies** — tasks as boxes, in the order their dependencies allow. Drag to move, use the buttons or
  Ctrl/⌘ + scroll to zoom. Click a task for its details.
- **Overview** — the project at a glance: its active sprint, the sprints planned and closed lately, and its tasks by
  status. Each sprint and count opens the board or the list on it.
- **Inbox** — what you noted for later. Add a line in the box at its top; an agent sorts the items into tasks with you
  (`/atm-triage-inbox`). An item another project's agent left for you says where it came from.
- **Code Reviews** — the project's reviews, those waiting on you first; a review opens with its overview, its diffs and
  its comments. What you write in a review (a comment, a reply, the summary) is kept as a draft as you type, so closing
  the tab loses nothing: it is back in its box the next time you open the review. Only what you send counts.
- **Documents** — the project's documents, as a tree or the most recently changed first, with a search; a click opens
  one in the document viewer.
- **Timeline** — the project's history and what's planned on one time axis: its sprints and releases, and the tasks
  done in them.
- **Progress** — each sprint's progress and an estimate of the agent work left, a burndown chart, and how busy the
  agents have been.
- **Agents** — who worked on what, and when: a lane per agent (🤖) or person (👤), with a bar per task. A green mark
  at the end of a bar means someone else completed it, usually a reviewer approving it. Zoom and move the time range,
  or tick **Live** to follow the current time.

**All Projects** has the same views across every project: Overview (the project cards), the **Omniboard** (every
project's Kanban in one), Task List, Code Reviews, Timeline, Progress and Agents.

## Filters and search

**Filters** narrows every view by sprint, type, status, priority, stage, label and who started the task (the last
three appear when the project uses them); the search box matches task keys, names, descriptions, types and labels.
Within a group, any selected value matches; across groups, all must match. Each button says how many tasks it would
show.

Your filters and search are **the tab's**: another tab of the project has its own, and changing one never changes
another. They are in the page's address too, so Back steps through them and a copied link opens with them. A tab
keeps its filters, search and options while it is open, over a reload too; a new tab, or the app started again,
opens on the active sprint and the defaults.

## Statuses and kinds

Each status has a **kind**, which decides what it means:

- **To Do** (kind `todo`) — not started.
- **In Progress** (`active`) — an agent is working on it.
- **In Review** (`review`) — the work is finished and waits for approval by you or another agent. Cards say how long
  it has waited. It doesn't count as agent work.
- **Blocked** (`blocked`) — it can't go on until someone decides something (below).
- **Done** (`done`) — finished. Only done tasks let the tasks that depend on them start.
- **Skipped** (`skipped`) — won't be done.

A project can name its own statuses in `tasks.json`; they look like the built-in status of their kind. **About**
lists the ones this project uses.

## Waiting on you

An agent that can't go on without a decision asks instead of guessing: the task is **Blocked**, and its card says
**Waiting on you** (or **on an agent**), for how long, and how many questions. The task's details list the questions.
Answer them to your agent, or with `atm task state <key> todo --answer '…'` (one answer per question); the task goes
back to To Do with your answers attached for the next agent.

A task **In Review** waits for you to look at it (an agent opens a code review of its work unless the task, its
component or the project says `review: none`, and goes on with other tasks meanwhile): approve it with `atm task review approve <key>`, ask for changes with
`atm task review request-changes <key> --reason '…'`, or reject it with `atm task review reject <key> --reason '…'`.

## Priorities and labels

Agents take the active sprint's tasks, the most urgent first:

- **P0** Critical / Required
- **P1** High
- **P2** Medium (tasks without a priority count as this)
- **P3** Low / Nice to have

**Labels** are tags that group tasks across sprints and types, such as `spike-2` or `ux`. They show as small chips on
the cards, and the filter and the search find them.

## Task keys

A task is known by its project's key and a number, such as `ATM-527`, so a task can wait for one in another project
(`LFB-5` blocked by `ATM-978`). A key marked **draft** is provisional: the task was added on a branch, and its number
may still move if another branch took it; it is final once merged into the main branch, and never changes after. An
older ID (`T-527`) or a key a task had before keeps finding it. A project still on IDs gets keys with
`atm project key set ATM`, which can also change the key later.

## The task details

Click a task for everything about it: its description, what it depends on and what depends on it, and

- **Who** — who created it, started it and completed it, and who worked on it before (from their handoffs);
- **Notes** — newest first: handoffs from an agent that had to stop, the outcome, review requests and rejections,
  your answers, and failures;
- **Conversation** — comments in threads, yours and the agents'. Mark a thread as an issue when it needs an answer or
  a change, and resolve it once that's settled;
- **Commit** — the commits that hold the task's work, and where they are now: on a branch, in a pull request, merged,
  released;
- **History** — on a project kept in sidedb, who changed the task and which fields, when. **Undo** takes back your
  last change to it (an edit, a start or a block), and **Redo** makes it again.

**Edit** changes a task's name, description, type, priority, labels, dependencies and files in place.

Descriptions, notes and questions are written in [CompMD](https://compmd.dev/), Markdown with components,
and render as (this Help and What's new render with CompMD too):

- **Markdown and GFM** — headings, lists (nested too), tables, task lists, code, quotes, alerts, footnotes and links;
- **Code and math** — a code block is highlighted by its language (` ```ts `), in light or dark with the dashboard;
  `$x^2$` and a `$$ … $$` block are typeset as math;
- **Diagrams** — a `mermaid` code block draws a diagram with [Mermaid](https://mermaid.js.org/), in light or dark
  with the dashboard, in a sandboxed frame;
- **The task's own values** — `{{md.data.task.status}}` shows the task's status as it is now;
- **References** — a link to a file of the project opens it in the document viewer; a requirement, a use case or a
  sentence linked by its text (a link ending in `#:~:text=…`) opens the document there, marked;
- **Images** — an image from the web shows as it is written, from its full address, with nothing to allow first;
- **As written** — anything the dashboard won't run: scripts and raw HTML.

A diagram is a fenced code block whose language is `mermaid`, holding the diagram's source, such as:

```
flowchart LR
  todo[To do] --> active[In progress] --> done[Done]
```

In a `mermaid` fence, it draws:

```mermaid {alt="To do, then In progress, then Done"}
flowchart LR
  todo[To do] --> active[In progress] --> done[Done]
```

## Documents

A task's files and the documents it refers to open in the **document viewer**, a window over the task's details:

- **What opens it** — a link to a file of the project in a description or note (`docs/design.md`, from the
  project's root), a link inside an open document (from that document's folder), and every entry of the task's
  **Files** list;
- **Where it opens** — at a heading (`docs/design.md#routes`), at lines of code (`src/app.ts#L40-L45`, marked in the
  line numbers), or at a piece of text (a link ending in `#:~:text=…`, marked until you click);
- **What it shows** — Markdown rendered as task text is, code and text files with their line numbers, images; it
  follows the file as it changes, without losing your place. Hidden files, files git ignores and key files aren't
  shown;
- **The window** — drag its title bar to move it and its corner to resize it (or the arrow keys, Shift to resize); it
  keeps its place. **Copy path** copies the file's path with its lines, for an agent; **Open on GitHub** shows the
  file in the repository. **‹** goes back to the document before, **×** closes it;
- **Its look** — the style in **Settings ▸ Documents**, beside the text size: **Theme** writes the document on the
  theme's own page, **GitHub** as a README, **Docs** in a narrow serif column for reading, **Magazine** with display
  headings and a drop cap. Each follows light and dark mode.

## Code reviews

An agent's work comes to you as a **code review**: its overview, its diffs and the threads of comments.

- **The page** — the header on one line (the review, its tasks, your decision), the files on the left, the threads on
  the right, each thread marked beside its lines in the document. Click a thread's lines to go there, or its mark to
  open the thread. Close either sidebar from its header. Press **?** for the keys: the next change or thread, the
  next file, the sidebars, zoom.
- **Rounds** — each time the agent answers, it adds a round. Pick what to compare in the document bar: a round alone,
  or everything since the start. Your comments stay on their line through every round, a rebase or a squash; a
  comment whose line is gone keeps the text it was on.
- **Updates** — what others do while you read waits behind a toast, so nothing moves under you; click it to see them.
  What you are typing is kept as a draft, through every update and when you close the tab.
- **Deciding** — approve once every comment is resolved, or ask for changes. An approval holds until new work lands on
  the task. A finished review still takes comments and replies, and can be reopened.
- **Live reviews** — a review of your working copy as it is now, against a commit you choose, with no rounds: comment
  as you go, and close it when you are done.
- **No one listening** — an open review whose agent isn't watching says so on the list and its page. Another agent
  can take it over (it does when it takes the task), and the review then answers to it.
- **On a shared branch** — your decision reaches the others with your next pull and push.

## Workflows and stages

A project pushes its work in one of two ways (**About** shows which; `/atm-push` asks the first time):

- **direct** — commits go straight to the main branch.
- **pull-request** — work goes to a branch and reaches the main branch through a pull request.

A done task can be further along: **In PR** (its pull request is open; the card links to it) and **Merged**. In a
pull-request project the Done column is split into these stages. Stages never hold anything up: the tasks that
depend on a task can start as soon as it is done.

## Where a project's tasks are kept

A project keeps its tasks, inbox and reviews in one of two places, which **About** names:

- **Task files** — `tasks.json` and its neighbors in `.agentic-task-manager/`, committed with the code. Sharing a
  change means a commit, a pull and a push.
- **sidedb** — a database that travels with the repository's remote on a ref of its own, never on your branch. Nothing
  to commit, and agents can't edit it by hand. Your changes reach others when you run `atm sync`, or on their own
  while the dashboard's service runs; the sync line in the footer says when it last worked and whether changes wait to
  go out.

`atm db convert --to sidedb` moves a project to sidedb, and `--to json-git` back, with nothing lost, in one commit.
New projects start on the task files.

## The archive

Finished tasks pile up on the task files (a project on sidedb needs no archive). `atm db archive` moves old ones to `tasks-archive.json`, so `tasks.json` stays small and quick
to read; agents do it when `atm` suggests it, and the footer says when the file has grown big enough. The header
counts the archived tasks.

The dashboard reads the archive only when you need it: the **Progress** tab and the activity details count archived
work, and **Include archived** in the filter bar adds the archived tasks to the search, the lists, the graph and the
Agents tab. A task that depends on an archived one shows it as "archived, done".

## The skills

`atm agents install` puts them where your agents read them. Ask for them by name (`/atm-loop-tasks` in Claude
Code), or in your own words ("loop the tasks"):

- `atm-create-tasks` — turn your requirements into tasks.
- `atm-plan-sprint` and `atm-close-sprint` — plan a sprint with you, and close it with you.
- `atm-do-task` — do one task: the next available one, or the one you name.
- `atm-loop-tasks` — keep doing tasks until none is left.
- `atm-push` — push the work (or open its pull request), watch CI and fix what fails.
- `atm-triage-inbox` — go through your inbox with you, turning items into tasks or setting them aside.
- `atm-serve` — start or stop this dashboard's server, one for all your projects.

## Running agents in parallel

Several agents can work on one project at once, in one checkout or in separate git worktrees: each agent claims the
task it works on, so no two take the same task, and the Kanban board shows who works on what. The board shows every
worktree of the project at once: a task is shown as it is on the branch where it got furthest, and a branch chip on
its card names that branch when it isn't the main worktree's. See
[Running agents in parallel](https://github.com/solo-swe/agentic-task-manager#running-agents-in-parallel) in the
README.
