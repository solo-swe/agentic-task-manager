## docs/settings-page-design.md:127 · round 1 · t1
> Today's Customization dialog, given room: three tabs, each what one part of it chooses.

- [x] **Hakan Serce** · 2026-12-12T03:40:58Z · c1
  I assume the view lists are not complete for brevity?
  - **claude:04883633** · 2026-12-12T03:41:35Z · c2
    Yes, I shortened them. A project has ten tabs and All Projects has seven. I’m putting all of them in the mock now, in their default order, and fixing All Projects’ Board, which is called Kanban now.

## docs/settings-page-design.md:125 · round 2 · t2
> ### 3.3 Customization

- [x] **Hakan Serce** · 2026-12-12T03:43:20Z · c3
  can we add the wireframes for Task cards and Header tabs as well?
  - **claude:04883633** · 2026-12-12T03:43:28Z · c4
    Yes. I’m adding a wireframe for each: Task cards with its chips, their order and text or color, beside a sample card, and Header with the pills’ three styles, each with a picture of how it looks.

## docs/settings-page-design.md:263 · round 3 · t3
> ### 3.4 Features

- [x] **Hakan Serce** · 2026-12-12T03:47:38Z · c5
  How does this work? It seems these are all listed in the Customization tab already? share the thinking before making any changes, and alternative options.
  - **claude:04883633** · 2026-12-12T03:48:10Z · c6
    You're right: as drawn, it overlaps. atm has no feature switch today, so Features was my reading of the task's line "enabling and disabling features". In the mock, each feature (Code reviews, Inbox, Documents, Timeline, Progress, Agents, Dependencies) is nearly a tab, and Views already shows or hides those tabs. Two switches for one tab is confusing. All a feature switch adds is reach: turned off, it would also hide the feature's counts in the sidebar and its menu items, and its tabs in both views at once.

    Options:

    - **A. No Features section.** Views is the one place. Hiding a tab hides only that tab; its counts and menu items stay. Simplest and nothing new to learn, but a hidden Inbox still shows its count.
    - **B. Features as the master switch, as drawn.** A feature turned off is gone everywhere, and Views orders and hides only the tabs of the features that are on. Complete, but two places change the same tabs.
    - **C. Merge them into Views.** The Views tab groups the tabs by feature (Tasks: Kanban, Task List, Dependencies; Code reviews; Inbox; Documents; Timeline; Analysis: Progress, Agents), each group with a switch. Turned off, the group's tabs, counts and menu items go everywhere. Turned on, its tabs are ticked and ordered as now. One place, with B's reach.
    - **D. Features only for what isn't a tab**, such as sprints, releases, components or agents' questions. Views keeps the tabs. This needs a list of those features, which I don't have.

    I recommend C, or A if hiding counts and menu items doesn't matter to you. If you meant something like D, tell me which features and I'll draw that. I won't change the doc until you choose.
    - **Hakan Serce** · 2026-12-12T04:00:06Z · c7
      Actually I like the features being the master switch, especially if we think about it as not just views but other things as well.

      Maybe show them disabled in the views (by the way we can call that view instead of customization) if the feature related with that is not enabled. But then we need to add more fine grained switches here for features. For instance, for Reviews, we can have the following as separate switches:
        - Reviews View
        - Live Reviews
        - Review Metrics (soon)
        - Agent Reviews (soon)

      Let's expand on this and see if we can make a sensible UX out of this.
      - **claude:04883633** · 2026-12-12T04:02:24Z · c10
        I've expanded it in the doc (round 4, §3.3 and §3.4):

        - **Features in groups**, each with a switch for the whole group and one for each thing in it. Tasks (always on: Dependencies, Sprints, Releases, Components), Code reviews (Reviews view, Live reviews, and Review metrics and Agent reviews grayed with *soon*), Inbox, Documents, Timeline (project, All Projects) and Analysis (Progress, Forecasts, Activity, Agents). A table says what each switch brings besides tabs: chips, counts and pills.
        - **A group's switch** grays its own switches and keeps what they were, so turning the group back on restores them.
        - **View** replaces Customization. Its *Views* tab is now *Tabs*, so the page doesn't read View › Views. A tab of a feature turned off stays in its place, grayed, with *off in Features* linking to its switch. A header pill whose feature is off is gone from the header.
        - **Off hides things in the dashboard only.** Nothing is deleted and agents work as before. Turning Reviews view off in a project whose tasks are reviewed warns you. A link to something turned off still opens it, with a *Turn on* bar.

        New questions in §4: are these the right groups, should a new user start with some features off, and should features be per user (as drawn) or per project?

## docs/settings-page-design.md:346 · round 3 · t4
> 2. **The sections on the left**, as macOS's and VS Code's settings do, or as tabs across the top?

- [x] **Hakan Serce** · 2026-12-12T04:00:29Z · c8
  on the left is good
  - **claude:04883633** · 2026-12-12T04:00:41Z · c9
    Noted: the sections stay on the left. I’m marking it decided in §4 in this round.

## docs/settings-page-design.md:412 · round 4 · t5
> 4. **On the web**, the same page at `/settings`, or the web keeps the ⋯ popup and only the app gets the page?

- [x] **Hakan Serce** · 2026-12-12T04:03:16Z · c11
  same both
  - **claude:04883633** · 2026-12-12T04:03:28Z · c12
    Noted: the web gets the same Settings page at /settings, and its ⋯ menu shrinks to the mode switch and Settings…, as the app’s does. I’m marking it decided in §4.

## docs/settings-page-design.md:404 · round 5 · t6
> ## 4. To decide

- [x] **Hakan Serce** · 2026-12-12T04:04:52Z · c13
  Hel can be a tab on the left, What's App and Help can be menu items after Settings in ... menu
  - **claude:04883633** · 2026-12-12T04:05:44Z · c14
    Done in round 6. Help is its own section, last in the list on the left (§3.6): today’s Help text with its headings as topics beside it. The ⋯ menu lists Settings…, What’s new and Help, and Help opens the page on that section. General keeps auto-refresh, the version and About. I read the first Help as Help and What’s App as What’s new. Tell me if you meant About for the first.

## docs/settings-page-design.md:444 · round 6 · t7
> - **The ⋯ menu** reaches it directly: *Help* opens the Settings page on this section.

- [x] **Hakan Serce** · 2026-12-12T04:08:25Z · c15
  Let's move Help on its own tab in the whole app, just like Settings or any other tab/view
  - **claude:04883633** · 2026-12-12T04:09:11Z · c17
    Done in round 7. Help is now a page of its own (§4), opened as a tab like Settings: in the app the same tab each time, on the web at /help. It lists today’s Help text’s headings on the left, as Settings lists its sections, and a link can open a topic. It’s out of Settings’ sections, the ⋯ menu’s Help opens it, and the Help dialog goes.

## docs/settings-page-design.md:410 · round 6 · t8
> - **General** keeps the rest: the web's auto-refresh, the version and About.

- [x] **Hakan Serce** · 2026-12-12T04:09:05Z · c16
  About should be a tab on the left alone
  - **claude:04883633** · 2026-12-12T04:09:44Z · c18
    Done in round 8. About is its own section, last on the left (§3.6). It holds what today’s About dialog shows, plus the version and whether it’s up to date, which leave General. General keeps only the web’s auto-refresh, and the About dialog goes.

## docs/settings-page-design.md:466-467 · round 8 · t9
> 1. **Features' groups and switches** (§3.4): the right groups, and the right things in each? Should a new user start
>    with some off (Timeline, Agents, Live reviews), or everything on and View keeping the first look small?

- [x] **Hakan Serce** · 2026-12-12T04:22:49Z · c19
  The following features are always enabled (not possible to disable, at least for now):
   - Project Kanban (not all projects), 
  - All Projects Overview 
  - basic code reviews (in Review lane, CR links from Task Details and Task Cards in Review)
  - **claude:04883633** · 2026-12-12T04:23:42Z · c20
    Done in round 9. Features opens with an Always on list without switches: a project’s Kanban, All Projects’ Overview, and basic code reviews (the Review lane and the review links in a task’s details and on its card). Tasks now has switches for Task List, All Projects’ Kanban and a project’s Overview. Code reviews’ switches cover only what’s beyond the basics: the Code Reviews tab, Live reviews and the two coming ones. The warning about deciding reviews is gone, since the lane always is. View’s Tabs mock grays the tabs turned off accordingly.
    - **Hakan Serce** · 2026-12-12T04:24:51Z · c21
      We can call the second one Omniboard
      - **claude:04883633** · 2026-12-12T04:25:21Z · c22
        Done in round 10. I took the second one to be All Projects’ Kanban. It’s now the Omniboard, as its feature switch and as its tab in View. Tell me if you meant All Projects’ Overview instead.
  - **claude:04883633** · 2026-12-12T04:30:58Z · c27
    Round 13: I’ve now taken this as the answer to the new-user question, the line it’s on. A new user starts with only these always-on features, and every other switch starts off. A user from before keeps everything on, so nothing they see goes away. §5 now lists only decisions.

## docs/settings-page-design.md:485 · round 10 · t10
> 3. **The search** at the top of the list: worth it with about twenty settings, or later?

- [x] **Hakan Serce** · 2026-12-12T04:26:59Z · c23
  Let's keep this as default, not in the feature list.
  - **claude:04883633** · 2026-12-12T04:27:21Z · c24
    Done in round 11. The search is part of the page from the start, with no feature switch, and it’s recorded as decided. I read your comment as being about the search, the line it’s on. Tell me if you meant something else.

## docs/settings-page-design.md:482-483 · round 11 · t11
> 2. **Per user or per project:** features as drawn are yours, for every project, as View is. A project that never
>    reviews could turn Code reviews off for itself instead; that is a project setting, kept in its task file, for

- [x] **Hakan Serce** · 2026-12-12T04:27:48Z · c25
  Let's start per user now.
  - **claude:04883633** · 2026-12-12T04:28:04Z · c26
    Done in round 12. Features are per user for now: yours, for every project, kept as View is. That’s recorded as decided. The only open question in §5 is now whether a new user starts with some features off.
