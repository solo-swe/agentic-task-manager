# Settings as a page: design

**Status: built (ATM-964, reviewed in CR-336 and CR-340).** The sections below are the proposal as reviewed; §6 says
where what was built differs from it.

Settings today is in three places: the ⋯ popup on the web, a sheet in the app, and the Customization dialog that
opens from either. This design puts them in **one Settings page**, opened as a tab, with a small menu left for the one
thing people change often: dark, light or system.

## 1. In short

- **The small menu** (the ⋯ in the title bar, as today): the mode switch, then *Settings…*, *What's new* and *Help*.
- **The Settings page**: one page with every setting, sections down a list on its left, each section a column of
  labeled rows on its right, a search at the top. A section that needs room (View) has tabs inside it.
- **Where it opens:** in the app, a tab in Open, the same one each time (*Settings…* or ⌘, shows it if it is open);
  on the web, the page at `/settings`, Back returning where you were.
- **Changes apply at once**, as they do today: no Save button. *Show everything* and *Back to the defaults* still ask
  first.
- **Help** becomes a page of its own too, opened as a tab the same way (§4).
- **Gone:** the ⋯ popup's controls, the settings sheet, the Customization dialog, and the Help and About dialogs.

## 2. The small menu

```wireframe {alt="The ⋯ menu, open under the title bar: the Dark, Light and System switch, then Settings…, What's new and Help"}
window "atm, the ⋯ menu" device=desktop:
  header:
    row justify=between:
      text "ATM · Kanban" bold
      button "⋯" id=more
  row justify=end:
    col 260:
      panel id=menu:
        text "Mode" muted
        row:
          button "☀ Light"
          button "☾ Dark" primary
          button "▭ System"
        separator
        button "Settings…   ⌘," id=open
        button "What's new"
        button "Help" id=help
        text "Updates as tasks change · last loaded 23:14" muted size=small
annotation "Opens the Settings page in a tab of its own (one only), or shows it" target="open" position=left
annotation "As today: the title bar's ⋯, in the app and on the web" target="more" position=bottom
annotation "Opens the Help page in a tab of its own (§4), or shows it" target="help" position=left
```

- The mode is the only setting here: people switch it by the time of day, the rest is set once.
- *What's new* opens today's What's new; *Help* opens the Help page, a tab of its own like Settings (Hakan, CR-336).
- On the web, the *last loaded* line stays here too: it says whether what you see is fresh, which belongs next to the
  page, not in Settings.

## 3. The Settings page

A page like a project's: the title bar names it (*Settings*), and it scrolls on its own. On its left, the sections;
on its right, the chosen section. A wide window shows them side by side; a narrow one stacks the list above.

### 3.1 Look

```wireframe {alt="The Settings page on Look: the sections on the left, the mode and the themes as a grid of swatches on the right"}
window "atm, Settings" device=desktop:
  row:
    col 200:
      panel id=sections:
        input placeholder="Search settings" id=search
        list:
          item "Look" chevron
          item "Documents"
          item "View"
          item "Features"
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "Look":
        text "Mode" bold
        row:
          radio "Light" group="mode"
          radio "Dark" group="mode" selected
          radio "System" group="mode"
        separator
        text "Theme" bold
        grid cols=4 rows=2 id=themes:
          cell "● Default" row=1 col=1
          cell "Nord" row=1 col=2
          cell "Solarized" row=1 col=3
          cell "Catppuccin" row=1 col=4
          cell "Tokyo Night" row=2 col=1
          cell "Gruvbox" row=2 col=2
          cell "High contrast" row=2 col=3
          cell "…" row=2 col=4
        text "Themes that draw the board" bold
        grid cols=4 rows=1:
          cell "Sticky notes" row=1 col=1
          cell "Hand-drawn" row=1 col=2
annotation "Each theme a card: its name and its colors, in this mode; a click applies it" target="themes" position=bottom
annotation "Filters the rows of every section by their names, as you type" target="search" position=right
```

- **The themes as cards**, not a list: each shows its colors in the current mode, so you can choose by sight. The
  two that draw the board (sticky notes, hand-drawn) are a group of their own, as the list's separator says today.
- **The mode** is here too, beside the themes it changes.

### 3.2 Documents

```wireframe {alt="Documents: the document style and the text size, with a sample paragraph drawn in both"}
window "atm, Settings: Documents" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents" chevron
          item "View"
          item "Features"
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "Documents":
        text "How the document viewer and a review's rendered side show a document" muted
        row:
          col fill:
            combo "Style" value="GitHub" options="Theme (the theme's page), GitHub, Docs, Magazine"
            combo "Text size" value="Medium" options="Tiny, Small, Medium, Large, Huge"
          col fill:
            panel id=sample:
              text "The design" bold size=large
              text "A paragraph of a document, in the style and size chosen, so a change shows here at once." 
annotation "A sample in the chosen style and size, updated as they change" target="sample" position=right
```

### 3.3 View

Today's Customization dialog, given room and renamed **View**: what the dashboard shows of what is turned on. Three
tabs, each what one part of it chooses. Features (§3.4) decides what there is to show; View decides how much of it,
and in what order.

```wireframe {alt="View: tabs for Tabs, Task cards and Header; the Tabs tab lists each view's tabs, each checked or not, dragged to order, those of a feature turned off grayed"}
window "atm, Settings: View" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View" chevron
          item "Features"
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "View":
        tabs:
          tab "Tabs" active
          tab "Task cards"
          tab "Header"
        row:
          col fill:
            text "A project" bold
            list id=project-view:
              item "⠿ ☑ Kanban"
              item "⠿ ☑ Task List"
              item "⠿ ☐ Dependencies"
              item "   Overview · off in Features"
              item "⠿ ☐ Inbox"
              item "⠿ ☑ Code Reviews"
              item "⠿ ☐ Documents"
              item "   Timeline · off in Features" id=off-tab
              item "⠿ ☐ Progress"
              item "   Agents · off in Features"
          col fill:
            text "All Projects" bold
            list:
              item "⠿ ☑ Overview"
              item "   Omniboard · off in Features"
              item "⠿ ☐ Task List"
              item "⠿ ☐ Code Reviews"
              item "   Timeline · off in Features"
              item "⠿ ☐ Progress"
              item "   Agents · off in Features"
            text "Overview's timeline strip · off in Features" muted
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Dragged by ⠿, or ⌥↑ and ⌥↓; one tab always stays" target="project-view" position=bottom
annotation "A tab of a feature turned off: grayed, not ticked or dragged; 'off in Features' goes to its switch" target="off-tab" position=right
```

```wireframe {alt="View's Task cards tab: the four chips, each checked or not, dragged to order, each shown as text or color, beside a sample card"}
window "atm, Settings: View, Task cards" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View" chevron
          item "Features"
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "View":
        tabs:
          tab "Tabs"
          tab "Task cards" active
          tab "Header"
        row:
          col fill:
            text "The chips a card shows" bold
            list id=chips:
              item "⠿ ☑ Priority      [Text | Color]"
              item "⠿ ☑ Kind          [Text | Color]"
              item "⠿ ☐ Labels        [Text | Color]"
              item "⠿ ☐ Components    [Text | Color]"
            text "Where a task stands (its sprint, stage, review, branch) shows when it applies" muted size=small
          col fill:
            text "A card, as it will look" bold
            panel id=card:
              text "ATM-964" muted size=small
              text "Settings as a full tab" bold
              row:
                button "P1"
                button "feature"
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Dragged by ⠿, or ⌥↑ and ⌥↓; a card may show no chip" target="chips" position=bottom
annotation "Updated as you choose: Color shows a swatch, its name in the tooltip" target="card" position=right
```

```wireframe {alt="View's Header tab: the Progress and Activity pills as Hidden, Basic or Advanced, each choice with a picture of the header it gives"}
window "atm, Settings: View, Header" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View" chevron
          item "Features"
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "View":
        tabs:
          tab "Tabs"
          tab "Task cards"
          tab "Header" active
        text "The Progress and Activity pills in a page's header" bold
        grid cols=3 rows=1 id=pills:
          cell "○ Hidden: no pills" row=1 col=1
          cell "● Basic: 12/40 done · 3 active, a tooltip on each" row=1 col=2
          cell "○ Advanced: the same, as buttons opening their popups" row=1 col=3
        separator
        row justify=end:
          button "Show everything"
          button "Back to the defaults"
annotation "Each choice a card with a picture of the header it gives; a click applies it" target="pills" position=bottom
```

- **Tabs** (today's *Views*, renamed so the section isn't View › Views): every tab each view can have, in the
  default order: a project's ten and All Projects' seven. A new user's projects show Kanban only and All Projects its
  Overview only; the mock shows a user who also turned on Task List and Code Reviews, with a project's Overview, the
  Omniboard, Timeline and Agents off in Features. A project's Kanban and All Projects' Overview are always
  there (§3.4).
- **A feature turned off** shows its tabs here grayed, in their place, neither ticked nor draggable, with *off in
  Features*, a link to its switch. They keep their place and their tick: turned back on, a tab shows as it did.
- **Task cards**: the chips a card shows (priority, kind, labels, components), in their order, each as text or as
  color, beside a sample card that shows the choice (today's *Task cards* part, ATM-905). The mock shows priority
  and kind turned on; a new user's cards show priority only, as text.
- **Header**: how the Progress and Activity pills show, hidden, basic (a new user's) or advanced, each with a
  picture of what it looks like (ATM-906).
- **Header**: a pill whose feature is off (the Progress pill with Progress, the Activity pill with Activity) is gone
  from the header, and the tab says so under the cards.
- *Show everything* and *Back to the defaults* stay at the section's foot and still ask first; they reset the three
  tabs together, as today, and never turn a feature on or off.

### 3.4 Features

**The master switch** for what the dashboard has (Hakan, CR-336): not only tabs, but what each part of atm adds
anywhere, a count in the sidebar, a menu item, a chip on a card, a pill. View (§3.3) then chooses how much of what is
on shows, and in what order.

**Always on**, with no switch, at least for now (Hakan, CR-336):
- **A project's Kanban** (not All Projects').
- **All Projects' Overview.**
- **Basic code reviews:** the Review lane, and the review links in a task's details and on its card while it is in
  review, which open the review to read, comment on and decide.

**Features in groups.** Each group is one part of atm, with a switch for the whole and a switch for each thing in it.

| Group | Its switches | What each brings |
|---|---|---|
| **Tasks** (no switch for the group: its Kanban is always on) | Task List | the Task List tab, in a project and in All Projects |
| | Omniboard | All Projects' board of every project's tasks, today its Kanban tab, renamed Omniboard |
| | Project Overview | a project's Overview tab |
| | Dependencies | the Dependencies tab |
| | Sprints | the Sprint filter, a card's sprint chip, the sprint markers and table in Progress |
| | Releases | the release view and its chips |
| | Components | the Components chip on cards (View's Task cards), the components table in Progress |
| **Code reviews** (beyond the basic ones, always on) | Reviews view | the Code Reviews tab in both views and its count |
| | Live reviews | reviewing your working copy as it is being made |
| | Review metrics (soon) | shown, grayed, *soon* |
| | Agent reviews (soon) | shown, grayed, *soon* |
| **Inbox** | Inbox view | the Inbox tab and its count |
| **Documents** | Documents view | the Documents tab; a link in task text still opens the document viewer |
| **Timeline** | Project timeline | a project's Timeline tab |
| | All Projects' timeline | All Projects' Timeline tab, its Overview's timeline strip |
| **Analysis** | Progress | the Progress tab and the header's Progress pill |
| | Forecasts | the forecast lines in Progress and on the pill |
| | Activity | the header's Activity pill and its deep dive |
| | Agents | the Agents tab in both views |

```wireframe {alt="Features: each group with a switch for the whole, and under it a switch for each thing it brings; Code reviews' two coming ones grayed with soon"}
window "atm, Settings: Features" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View"
          item "Features" chevron
          item "Notifications"
          item "General"
          item "About"
    col fill:
      section "Always on":
        text "A project's Kanban · All Projects' Overview · basic code reviews: the Review lane and the review links in a task's details and on its card" muted id=always
      section "Tasks":
        toggle "Task List" on
        toggle "Omniboard" off
        toggle "Project Overview" off
        toggle "Dependencies" on
        toggle "Sprints" on
        toggle "Releases" on
        toggle "Components" off
      section "Code reviews":
        row justify=between:
          text "More than the Review lane: the Code Reviews tab, live reviews" muted
          toggle "" on id=group
        toggle "Reviews view" on
        toggle "Live reviews" on
        row:
          text "Review metrics" muted
          text "soon" muted size=small
        row:
          text "Agent reviews" muted
          text "soon" muted size=small
      section "Inbox" id=inbox:
        row justify=between:
          text "Notes for later, triaged into tasks" muted
          toggle "" on
      section "Documents":
        row justify=between:
          text "The project's Markdown files" muted
          toggle "" on
      section "Timeline":
        row justify=between:
          text "Sprints and releases over time" muted
          toggle "" off
        text "Project timeline" muted
        text "All Projects' timeline" muted
      section "Analysis":
        row justify=between:
          text "Charts, forecasts and who is doing what" muted
          toggle "" on
        toggle "Progress" on
        toggle "Forecasts" on
        toggle "Activity" on
        toggle "Agents" off
annotation "The group's switch: off grays its switches and keeps what they were, so on brings them back" target="group" position=right
annotation "A group of one thing has its switch on the group's line" target="inbox" position=left
annotation "Listed, without switches, so it is clear what can't be turned off" target="always" position=right
```

- **The group's switch** turns the whole part off; its own switches gray out and keep their setting, so turning the
  group on again restores them (Timeline above). A group with one thing (Inbox, Documents) is one switch.
- **Coming features** are listed grayed with *soon*, so people know they are planned; they can't be turned on.
- **Off is what the dashboard shows, never what atm does.** No task, review or note is deleted or changed, and agents
  work as before. With Code reviews off, a task in review is still decided: from the Review lane and its review link,
  which are always on.
- **A link to something turned off** (an address, a Timeline named in a note) still opens it, with a bar: *Timeline
  is off · Turn on*.
- **Turned on**, a feature's tabs are ticked in View and come back where they were in the order; a feature never
  turned on before puts them at the end.
- **A new user's** features: only those always on (a project's Kanban, All Projects' Overview, basic code reviews);
  every other switch starts off, to turn on here (Hakan, CR-336). A user from before keeps every feature on, so
  nothing they see goes away.

### 3.5 Notifications and General

```wireframe {alt="Notifications in the app: the count on the icon and the notifications; General: auto-refresh on the web"}
window "atm, Settings: Notifications" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View"
          item "Features"
          item "Notifications" chevron
          item "General"
          item "About"
    col fill:
      section "Notifications":
        text "When a task starts needing you" muted
        toggle "The count on the app's icon" on
        toggle "A notification" on
      section "General":
        row:
          toggle "Auto-refresh (the web)" on id=refresh
          combo "every" value="5 s"
annotation "On the web only: the app updates as tasks change" target="refresh" position=bottom
```

- **Notifications** shows in the app only; on the web the section says the app does them.
- **General** keeps the rest: the web's auto-refresh.

### 3.6 About

```wireframe {alt="About as a section of its own: atm's name and version, whether it is up to date, and what today's About dialog shows"}
window "atm, Settings: About" device=desktop:
  row:
    col 200:
      panel:
        list:
          item "Look"
          item "Documents"
          item "View"
          item "Features"
          item "Notifications"
          item "General"
          item "About" chevron
    col fill:
      section "About":
        text "atm" bold size=large
        text "0.49.0 · up to date" muted id=version
        text "What today's About dialog shows: the description, author, license and repository"
        button "What's new"
annotation "In the app: an update, when there is one, with its button" target="version" position=right
```

- **About** is a section of its own, last on the left (Hakan, CR-336): today's About dialog, with the version, which
  leaves General. The About dialog goes.

## 4. The Help page

Help leaves the dialog and becomes **a page of its own, opened as a tab like Settings** (Hakan, CR-336): in the app, a
tab in Open, the same one each time; on the web, the page at `/help`, Back returning where you were.

```wireframe {alt="The Help page: its topics down the left, the chosen one's text beside them"}
window "atm, Help" device=desktop:
  row:
    col 200:
      panel:
        list id=topics:
          item "Getting started" chevron
          item "Tasks and the board"
          item "Code reviews"
          item "Keyboard shortcuts"
    col fill:
      section "Getting started":
        text "Today's Help, given the room of a page: the same text, its headings as the topics beside it." muted
annotation "The headings of today's Help, each a topic, laid out as Settings' sections are" target="topics" position=bottom
```

- **What it shows:** today's Help text (`docs/help.md`), its headings listed as topics on the left, as Settings lists
  its sections; the chosen one's text on the right, the page scrolling on its own.
- **How it opens:** the ⋯ menu's *Help* opens it, or shows it if it is open. Its address
  is a route like Settings', so a link to a topic (`/help#code-reviews`) opens it there.
- **Gone:** the Help dialog.

## 5. Decided

All with Hakan, in CR-336:

- The sections on the left.
- The same page on the web and in the app, the web's at `/settings`.
- Customization renamed View; Features the master switch, a feature turned off grayed in View.
- Always on, with no switch: a project's Kanban, All Projects' Overview and basic code reviews. A new user starts
  with those only, every other feature off, to turn on in Features.
- All Projects' Kanban named the Omniboard.
- Features per user for now, yours for every project, kept as View is; per project perhaps later.
- The search at the top of the sections, there from the start, part of the page and not a feature to switch.
- Help a page of its own, opened as a tab like Settings; What's new and Help in the ⋯ menu.
- About a section of its own on the left.

## 6. As built (ATM-964)

What changed from the proposal while it was built, with Hakan in CR-340:

- **Six sections:** Look, Documents, Header and tabs, Features, General, About (`/settings/<section>`: `look`,
  `documents`, `tabs`, `features`, `general`, `about`; `/settings` is Look). View became **Header and tabs**, its
  Task cards moved to Look, and Notifications joined General.
- **Look:** the mode; the **board** (Cards, Sticky notes or Hand-drawn), apart from the colors; the **color theme**, a
  combo box rather than cards, the drawn boards' palettes in it as Blackboard and Notebook, and **Custom**: one's own
  colors for each mode, from the current theme's, with *Reset*; then **Task cards**, the chips and their looks beside
  a sample card.
- **Documents:** the style, the text size as a slider from Tiny to Huge, and a preview drawn in both.
- **Header and tabs:** a project's tabs and All Projects', each shown or not and dragged or moved with ⌥↑ and ⌥↓,
  with *Show all* and *Reset*; then the pills, as three cards. A tab of a feature turned off is grayed, *Off in
  Features* linking to its switch.
- **Features:** fewer switches than §3.4's table. A view that is only a tab (Task List, the Omniboard, Dependencies, a
  project's Overview, Documents, Code Reviews, Agents) has none: Header and tabs shows or hides it. The groups:
  Tasks (Sprints and Releases, *soon*; Components), Code reviews (Live reviews; Review metrics and Agent reviews
  coming), Inbox, Timeline (with *Timeline strip on Overview*, the customization's own choice), Analysis (Progress;
  Forecasts, *soon*; Activity) and **Projects** (Workspaces; Remote projects coming). Sprints, Releases and Forecasts
  are listed but can't be switched yet: taking them out of the pages is a task of its own. Workspaces off hides the ⋯
  menu's *Workspaces…*, and in the app the menu bar's Workspaces menu and the sidebar's workspace switcher.
- **General:** Updates (the web's auto-refresh; in the app, that the page updates as tasks change) and
  Notifications (the app's count on its icon and its notification; on the web, a line saying the app does them).
- **About:** atm's name, version, author, license, source and what renders its text; no *What's new* button. The
  title bar's version chip is gone: the ⋯ menu's *What's new* says *new* while this version's notes are unread.
- **The ⋯ menu:** the mode, then *Settings…* (⌘,), *Workspaces…* (with the feature on), *What's new* and *Help*; on
  the web, when the tasks were last loaded. The same menu in the app; its sheet is gone.
- **One tab each:** Settings, Help and the Workspaces screen open in the app in a tab of their own, or show the one
  open, from the menu bar, the ⋯ menu or a shortcut; on the web they are pages, Back returning where you were.
- **Help's topic** is in its query (`/help?topic=the-task-details`), not a `#` anchor, which the app's links don't
  carry.
- **Back buttons** name a page as its tab does: *Code Reviews*, *Omniboard*, *Overview*.

## 7. Sidebar (ATM-1091)

A seventh section, after Header and tabs (`/settings/sidebar`): what the atm app's sidebar shows, beside a sample
sidebar of two projects that follows each choice, as the sidebar does at once. Kept in the browser's preferences, as
Documents' choices are.

- **Color stripe:** each tab's project color at its left edge, on or off.
- **Project names:** the key, the name, or both (`ATM · Agentic Task Manager`), in the Projects rows and the project
  headers. A tab has little room: with both it gives the key, as before.
- **Tabs:** each titled with its project (`ATM - Tasks`, as before), or **grouped by project**: in Pinned and in Open,
  each project's tabs under a subtle header with its logo and name (as a machine's, ATM-1092), the groups in the order
  of their first tab, each tab titled without its project (`Tasks`); the tabs of no project (All Projects', Settings) under
  *Other*, keeping their whole title. A screen reader hears the project with each tab. A dragged tab lands within its
  project's group, or between groups when its section has none; the hidden sidebar's rail keeps each header's line,
  its logo alone.
- **Remote projects** are always grouped under their machine (ATM-1092): nothing to set.

## 8. Review, a switch (ATM-1119)

Basic code reviews are no longer always on: **Review** is the Code reviews group's switch, and Live reviews sits under
it.

- **Off** hides the Review lane while no task is in review, and the review links on the cards, in the task list, on
  the Omniboard and in a task's details. A task in review keeps its lane and still says *In review*: off hides the
  feature, never a task.
- **A new user's** Review is off. Someone who kept their features before there was a switch has it on, so nothing
  they had goes away.
- **The review mode for new projects**, under the switch: none, async, blocker or batch, each with a line on what it
  means. A project created from the dashboard, the app or `atm db init` starts with it as its `meta.review`, unless
  its meta file gives one. While Review is off the mode is none, and the choice is kept for when it is on again.
  Until one is chosen it is async, as new projects were before.
- **Only new projects:** a project you already have keeps its own mode, which an agent changes for you.
