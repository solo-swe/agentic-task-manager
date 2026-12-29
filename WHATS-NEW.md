# What's new

The short version, for people using atm. The full list of changes, for developers, is in CHANGELOG.md.

## [0.53.0] - 2026-12-29

- Keep a project's tasks and reviews in sidedb, a database that travels with your git remote: no task commits, and
  one command moves a project there and back.
- Big projects feel small: each tab opens in one request, a refresh brings only what changed, and a code review of
  hundreds of files opens as fast as a short one.
- Every task has a conversation: comment, ask a question, and resolve the thread when it's settled. The inbox works
  like your task lists, with editing in place.
- See who changed a task and when, and undo its last change.
- Jump anywhere with the keyboard: each sidebar entry and tab has a number, shown while ⌘ or Ctrl is held, and the
  keys are yours to set. A shortcut adds an inbox item from any app.
- The app looks crisper, with the Inter font built in.

## [0.52.0] - 2026-12-20

- The review page is new: one header, the threads beside the document, both sidebars close, and it opens in a moment
  however long the review has run.
- Your comments stay on their line through every new round, a rebase or a squash, and nothing you type is lost while
  the page updates.
- Approving works as you'd expect: an approval holds until new work lands, and a finished review still takes comments.
- Work follows whoever takes it: a task an agent is on never locks anyone out, taking it over takes its reviews too,
  and atm tells you when no one is listening to a review.
- See where a project stands at a glance in the terminal, and finish a blocked task yourself in one step.
- Tabs remember where you were in each project, and the sidebar's tabs can be minimal or cards, pinned with a click.

## [0.51.0] - 2026-12-17

- Agents send their work to you for review by default, and go on with other tasks while it waits.
- Choose what the app's sidebar shows for each project, with a preview, and what counts as needing you and where
  that count shows.
- Projects from another machine sit under that machine's name in the sidebar, and machines on any SSH port can be
  added.
- Task descriptions can use everything documents can: data files, components from the registry, their own settings.
- Videos and music players in documents play in the app, and charts can load their data from the web.
- When adding a machine fails, the app says which step went wrong and what to do about it.

## [0.50.0] - 2026-12-14

- Add a build box or a server you reach over SSH, and put its projects in a workspace beside your own, in the app.
- Projects on another machine work as yours do: they update live and take your reviews, and while the machine is
  away you still see them as last seen.
- Open the dashboard from another of your devices through an SSH tunnel, and have atm start when you log in.
- atm for Windows comes as an installer, and the app there uses Windows' own title bar.
- Fixes for reviews: the Submit popup looks right again, and a comment you're writing is saved as a draft as soon as
  you click away.

## [0.49.0] - 2026-12-13

- Settings and Help are pages of their own: every setting in one place, with a search, and the dark and light switch
  still a click away in the ⋯ menu.
- Choose what you see: your tabs, in your order, the chips on task cards, the header's pills, and the parts of atm
  you use. Your choices follow you to every browser and the app.
- The app has one layout: your projects at the top of its sidebar, in your order, ⌘1 to ⌘9 to jump to them. Updating
  keeps all you saw, and offers the minimal look.
- Documents show everything they use, their own images too, and print or save as a PDF from the document viewer.
- A few people can share one branch for a sprint, each with their own agents, and see who started and finished each
  task.
- Check for Updates always answers now, and a review's Final view no longer blinks while the review updates.

## [0.48.0] - 2026-12-04

- What you write in a review is kept as you type, so a comment is never lost, even if you close the tab.
- Each tab keeps its own filters and search, and a copied link opens with them. Filters no longer come back after a restart: tell us if you miss that.
- Reopen a tab you closed with ⇧⌘T, and freeze a tab to keep it where it is: its links open in new tabs.
- In the project-focused layout, a project's links stay in its own tab instead of opening more tabs.
- The hidden sidebar keeps every tab in place, so showing it never moves what you were about to click.
- Updates arrive as one slim line at the bottom, with an Update button and a What's new link.

## [0.47.0] - 2026-12-02

- Workspaces in the app: give each one an icon and a color, and switch with a click on the sidebar or the Workspaces menu.
- Each workspace keeps its own tabs, so switching shows them as you left them.
- A Workspaces screen to create workspaces, reorder them, and add or remove projects, from a folder too.
- Right-click a project to add it to another workspace, or move it there.
- Zoom in and out on documents, or fit them to the window.
- Reviews are steadier: a reply arriving no longer moves the page or loses what you were writing.

## [0.46.0] - 2026-12-01

- A new tab-focused layout for the app: your tabs in a sidebar, pinned ones kept, and each tab's tools in the title bar so its content has more room.
- Tasks and documents open as pages of their own, in their tab.
- Reply on inbox ideas: leave a note, ask a question, answer one. Agents ask instead of guessing.
- A Timeline of sprints, releases, tasks and reviews, for one project or all of them, and the last two weeks on the Overview.
- Inbox ideas are named with their project, like ATM-IN-15, so each name says where it belongs.
- atm's license is now the Apache License 2.0 (it was MIT).

## [0.45.0] - 2026-11-30

- Find text in a document or a review with ⌘F, every match highlighted.
- On the board of all projects, each project has its own color, and you can choose which projects it shows.
- The Inbox shows what became of each idea: planned, in progress, closed or discarded.
- Tasks, comments and documents can draw wireframes, cards and columns.
- Reviews are more reliable: later rounds show only the review's own changes, and resolving a comment shows at once.

## [0.44.0] - 2026-11-24

- In the app, the sidebar picks a project (or all of them) and lists what to open for it, from Overview to Analysis,
  each in its own tab.
- A new Inbox: jot an idea down without interrupting your agents, then sort it into tasks later with an agent's help.
- A new Documents page lists your project's Markdown files, to find and read any of them.
- The app starts faster, shows the right page from the start, and no longer grows in memory while agents work.
- Reviews open about twice as fast, keep your place and your unsent comment, and can show a file as it is after the
  change.

## [0.43.0] - 2026-11-23

- In the app, each tab remembers where you have been: Back and Forward, and the arrows in the title bar, go through
  that tab's own pages.
- Cards, rows and links behave as in a browser: ⌘-click opens a new tab, and right-click shows Open, Open in New Tab,
  Copy Link and more.
- A review you were writing waits on its tab while you look at another, and Settings stays open as you switch.
- Every page you can see has its own link, down to a review's Diffs tab and a comment in it.
- Agents listening for your review comments no longer slow your computer down while they wait.
- Progress, forecasts and stats come from atm itself, so they agree everywhere, and the overview's Progress tab no
  longer loads every project's tasks.

## [0.42.0] - 2026-11-20

- Comment on rendered Markdown in a review just as on code, and see the comments beside the page, each with a line
  to the text it is about.
- Long lines wrap side by side too, the line numbers sit right beside their text, and the lines no longer show
  stripes between them.
- Going to a file in a review stays on it, and a live review no longer jumps while you read it.
- Pick a text size for documents in Settings, and see a review's images, before and after.
- In the app, a More menu lists the tabs that don't fit, and a review's back arrow takes you back where you came from.

## [0.41.0] - 2026-11-19

- See which reviews wait for you from anywhere: a count in the sidebar and in what needs you, and each task's review
  badge says where its review stands.
- Watch an agent's work as it happens in a live review, and comment while the change is still being made.
- Write comments as drafts and send them all with your decision, edit your own comments, or poke a review to nudge
  its agent.
- Long reviews open and scroll smoothly, and Markdown files show as whole pages, folded around what changed.
- Agents no longer miss your comments: atm notices when an agent stops listening and tells it to start again.
- Task numbers stay plain from the start; if two branches pick the same number, one moves on merge and its old
  number still finds it.

## [0.40.0] - 2026-11-17

- Code reviews live in your project now: agents open one when a task needs your review, and wait for your answer.
- Review in the dashboard or the app: a Reviews tab for each project, and a page for each review with its overview,
  its changes side by side and every comment.
- Hover a line and click its +, or drag over several lines, to comment right where the change is.
- Resolve, reopen and reply to comments in place; once nothing is left open, approving is one click.
- Markdown files show both ways: as text, or rendered as a page with its line numbers.
- Agents answer your review comments as you write them, and never decide a review for you.

## [0.39.0] - 2026-11-17

- atm names tasks by their short keys everywhere, never by a long ID.
- The Help describes atm as it is today: sprints, workspaces, and how to answer a blocked task.
- Many agents working at once wait their turn instead of giving up.
- Holding a task while a long command runs works on Windows too.

## [0.38.0] - 2026-11-17

- Tasks can have short keys like ATM-123, and old task IDs still find their task. Update atm on every computer that
  works on a project before you give it a key.
- A task can depend on a task in another of your projects, and shows that task's status and a link to it.
- Codex, Copilot, Cursor, OpenCode and Antigravity can use atm's skills too, not just Claude Code.
- atm's output in the terminal is easier to read: lined-up columns, sections and colors.
- Links in the app (About, Help, pull requests) open in your browser.

## [0.37.0] - 2026-11-13

- The app is called Agentic Task Manager now, in its menus, the Dock and the app switcher; the command is still atm.
- Updating the app shows how far the download is, and the app restarts on the new version by itself.
- The app's sidebar runs the full height of the window, and each project's progress is in its own tab.
- Drag the app's tabs to reorder them.
- Rename a sprint, a release, a component, a label or a status, and every task follows.

## [0.36.0] - 2026-11-12

- The app works like a desktop app now: tabs in its title bar, a sidebar of your projects, and a status bar.
- Open a project or a task in a new tab with ⌘-click, and switch back to a project instantly.
- The app's windows and tabs come back as they were when you start it again.
- The app's icon shows how many tasks need you, and a notification tells you when one starts to; both can be turned off.
- Settings open from the app's menu (⌘,), and its menus have shortcuts for the views, tabs and windows.

## [0.35.0] - 2026-11-10

- Diagrams in task details and documents now draw in the app, as they do in the browser.
- The app shows changes to your tasks as they happen, without refreshing.
- The app can update itself: from the next release on, it offers the new version and installs it when you say so.

## [0.34.0] - 2026-11-09

- There is an atm app for the Mac now: install it with Homebrew, and it brings its own atm for your agents.
- The app shows the same dashboard as the browser, and atm:// links open it at the page they name.
- One button in the app connects atm's skills to your agents.
- Group your projects into workspaces and switch between them, in the app and in the dashboard.
- Your projects carry over to atm's new home folder, and an older atm on the same Mac keeps finding them.
- Diagrams don't draw in the app yet: they come in the next release. The dashboard in your browser draws them as before.

## [0.33.0] - 2026-11-08

- atm is its own program now: install it with Homebrew or download it, and update it the same way.
- One command puts atm's skills into your agents, so Claude Code and other tools can work through your tasks.
- Your projects, tasks and dashboard carry over as they are; only the skills' names changed, to /atm-loop-tasks and the like.

## [0.32.0] - 2026-11-06

- This is the last version of atm as a Claude Code plugin: next, atm comes as its own program and puts its skills into your agents.
- To switch, follow "Moving to the atm CLI" in atm's README; your projects, tasks and dashboard carry over as they are.
- An agent keeps its task while it works, even in tools without atm's hooks: anything it asks atm renews its claim.

## [0.31.0] - 2026-11-06

- atm's commands are grouped by what they act on, and one command moves a task to any state: fewer to remember.
- Approving, rejecting or asking for changes on a review is always your decision, and a task leaves review only by it.
- Your shell can complete atm's commands, task IDs and sprint names as you type.
- Nothing to install: everything atm needs comes with the plugin.
- atm never runs commands for an agent: agents run their own, each with your permission rules.
- Every dashboard page and every task has its own address, so you can bookmark and share them; old links still work.

## [0.30.0] - 2026-11-04

- Markdown documents show a number for every line, beside its text, as code does; a link to a line marks just that line.
- Clicking a card on the Omniboard opens the task right there, without leaving the board.
- Files inside a git submodule open in the document viewer too.
- A long contents list stays readable and scrolls.
- Agents can commit a whole generated folder at once, such as a rebuilt runtime.

## [0.29.0] - 2026-11-03

- Files and documents a task links to open right in the dashboard, in a window you can move and resize.
- A link can point at lines of code or a sentence in a document: it opens there, marked.
- Code is highlighted, math is typeset, and documents show line numbers and a contents list.
- Pick how documents look: your theme's page, GitHub, Docs or Magazine.
- Requirements and use cases are listed one per line, and link to where they are defined.

## [0.28.0] - 2026-11-03

- Task descriptions and notes look richer: tables, checklists, nested lists and callouts render as they should.
- Diagrams written in task text are drawn, in light or dark to match the dashboard.
- A task's text can show the task's own live values, such as its status, so they never go stale.
- Agents know what they can write, so the tasks they create read better.
- Help and What's new look like task text, and keep their title in view as you scroll.
- What's new shows the latest releases, with a link to all the others.

## [0.27.0] - 2026-11-03

- A task file with mistakes in it no longer blanks the dashboard: it keeps showing your tasks, and tells you what's wrong.
- The dashboard and atm now agree on what's ready, what waits and how each task is reviewed, also for tasks in other worktrees.
- Tasks waiting only on archived work show as ready.
- When two agents grab the same task at the same moment, exactly one gets it.
- A detached checkout shows its commit wherever a branch would be, instead of nothing.

## [0.26.0] - 2026-11-02

- The Projects Overview has Activity, Progress and Agents views of all your projects together, each project in its own color.
- Project cards show at a glance what is being worked on, what comes next and what needs you.
- Task List cards show more: how a task starts, how it ended, who worked on it and for how long.
- The dependency graph keeps the tasks you're looking at in view as you filter, and glides to each new view.
- The all-projects board shows exactly your active sprints' tasks, and "needs you" counts only what you can act on now.
- Archived tasks are one click away, and the overview counts them in its numbers.

## [0.25.0] - 2026-11-01

- The board opens on the active sprint, with its goal, due date and progress, and hints for what to do next.
- The task list groups tasks by sprint, label or component, so planning from the backlog is one view.
- See each sprint's velocity, and how far each part of your project has come.
- Search and filters now sit in the title bar, leaving more room for your tasks.
- Share a link that opens the board on a sprint.
- Tasks reopened after their sprint closed are flagged, so no work gets lost.

## [0.24.0] - 2026-10-31

- Phases are now sprints: plan one with a goal and a due date, and agents work through it, then close it and carry what's left.
- See what each release holds and what's still missing, with a notes draft to copy when it ships.
- Choose how work is reviewed: right away, as it goes, or all together at the end of the sprint.
- Mark the work you want to do yourself with an agent, and unattended loops leave it for you.
- The board's "Next up" is always the task the agent really takes next.
- A task's details show how it ended and the tasks it's related to or duplicates.

## [0.23.0] - 2026-10-30

- The Kanban board keeps all its columns when you filter by status, so the board doesn't change shape.
- Gray out finished tasks in the dependency graph with the new "Dim done" button, to see what's left.
- The dependency graph is laid out more clearly: chains run in straight lines, with fewer crossing arrows.
- Hover a task in the dependency graph to light up everything it waits for.
- A new Sticky notes theme: your Kanban on a blackboard or a whiteboard, with tasks as colorful sticky notes.
- A new Hand-drawn theme: your Kanban sketched in pencil on a notebook page, or in white pen on a black one.

## [0.22.0] - 2026-10-27

- A task's details no longer show a scrollbar: the title stays put, and hints say when there's more above or below.
- Jump around a task's details from the new handles on the left: Info, Dependencies, Notes, Activity and Ref.
- Dependencies in a task's details fit on one line each.
- What's new scrolls the same way, without a scrollbar.

## [0.21.0] - 2026-10-27

- atm moved to github.com/solo-swe/agentic-task-manager. Installed it before? Remove the old marketplace and add the new one, as the README explains.
- Shorter titles: "Projects Overview" for all projects, and just the project's name on each project.
- The Activity details no longer mix up the period you picked with the size of the bars.
- A tidier Project tab: no extra line under the name, and its two panels line up.
- The board of all your projects is now the Omniboard. It fits your window, and long columns scroll on their own, like a project's Kanban.

## [0.20.0] - 2026-10-27

- All projects has a Board tab: what's being worked on, waiting for you and just finished, across every project, with a search box.
- A new Project tab shows who works on a project, its vocabulary, and stats such as agent time and how long tasks take.
- Activity and Progress now show where the time went: agents working, waiting on you, or idle.
- The Kanban opens first and no longer makes the page scroll; long columns show how many more cards are above or below.
- atm is hardened against hostile task files and repositories, and agents treat task text as information, not commands.

## [0.19.0] - 2026-10-26

- Notes, questions and answers show formatting: code, lists, bold text and links.
- The Kanban uses your whole screen height, so you see more cards before scrolling.
- Long or many labels on a Kanban card stay on one line; click "+N" to see them all.
- With many phases, the Phase filter shows only the active ones, with a button for the finished ones.
- The About dialog names the project you're looking at, with its logo.
- The Idle number in Activity fits on one line, and its color now matches the charts.

## [0.18.0] - 2026-10-26

- Project cards show what agents are working on right now, by task name, or what comes next.
- Each card shows its branch and latest pull request, with a link.
- See the last task each project finished, and how long ago.
- The cards are laid out the same way, so a row of projects lines up neatly.

## [0.17.0] - 2026-10-26

- Your projects can have logos: on their cards, in the project selector and next to the title.
- Project cards show rings for the phases you're working on, and line up neatly.
- "Needs you" takes you straight to the task waiting for you, or lists them.
- "Active phases only" now shows what's in progress plus the phase you just finished, and is on by default.
- Agents working in parallel no longer take each other's tasks, and a question answered once counts everywhere.

## [0.16.0] - 2026-10-26

- Agents working in separate git worktrees all show on one board, each task with the branch it's on.
- Commits and pull requests in a task's details link to GitHub, GitLab, Bitbucket or Codeberg.
- Progress leaves out skipped tasks, so a phase with only skipped tasks left counts as finished.
- Task details show when work started, when it finished and how long it took.
- When an agent's time on a task ran out, it now says so and how to carry on.

## [0.15.0] - 2026-10-25

- One dashboard now shows all your projects: switch between them with the arrow next to the title.
- **All projects** shows every project at a glance: its progress, what it's working on, and what needs you.
- The dashboard comes with the plugin, so updating the plugin updates it. No more updating each project.
- When a new version is ready, the open dashboard offers to reload.
- Open it with `/atm:serve`, which you only need once for all your projects.

## [0.14.0] - 2026-10-25

- Five more color themes: Ayu, Night Owl, Gruvbox, Noctis and Sublime Material, each in light and dark.
- Pick a theme with the arrow keys; the menu opens on the one you use.
- The Progress tab can show only the phases you're working on, hiding ones finished a while ago.
- Task descriptions show formatting: headings, lists, code and links.
- Activity titles say which period you picked, such as "this week".
- What's new (this list) is now short and written for you; the full details stay in the changelog.

## [0.13.0] - 2026-10-24

- Agents can ask you a question instead of guessing, or hand finished work to you for review. The dashboard tells
  you when a task needs you.
- Push your work and get CI green with `/atm:push`, straight to your main branch or through a pull request.
- Tasks can have priorities and labels, and your project can name its own statuses, phases and types.
- Each task shows who created, started and finished it, notes from the agents, and its pull request.
- Old finished tasks can be archived, so big projects stay fast.
- Help and About in the footer explain the dashboard.

## [0.12.0] - 2026-10-24

- Light and dark mode, and six color themes.
- A new top bar with your progress and recent activity; click either for the details.
- Search tasks by keyword, and see how many tasks each filter would show.
- An Agents tab shows who worked on what, and when.
- The dashboard remembers your filters, tab and view for each project.

## [0.11.0] - 2026-10-23

- Several agents can work on one project at once without getting in each other's way.
- The dashboard shows which agent is working on each task.
- Branches that changed different tasks now merge cleanly.

## [0.10.0] - 2026-10-23

- `/atm:serve` starts the dashboard for you in the background.
- Everything atm needs now lives in one folder in your project, `.agentic-task-manager/`.
- atm now needs Python 3.9 or newer, which macOS already has with its developer tools.

## [0.9.0] - 2026-10-23

- A Progress tab with a burndown chart and an estimate of the work left in each phase.

## [0.8.0] - 2026-10-23

- A Kanban board, with a "Next up" marker on the task the agent will pick next.

## [0.7.0] - 2026-10-22

- This What's new panel.
- The dashboard refreshes itself every 5 seconds by default.

## [0.6.0] - 2026-10-22

- Zoom and pan the dependency graph, with a minimap for large ones.

## [0.5.0] - 2026-10-22

- A rebuilt dashboard that looks the same, and is now tested automatically.

## [0.4.0] - 2026-04-05

- An activity timeline, and `/atm:update-dashboard` to get the latest dashboard.

## [0.3.0] - 2026-04-04

- Internal changes only.

## [0.2.0] - 2026-04-04

- The plugin is now called `atm`: `/atm:create-tasks`, `/atm:do-task`, `/atm:loop-tasks`.

## [0.1.0] - 2026-04-03

- First release: turn requirements into tasks, let agents work through them, and watch it all on a live dashboard.
