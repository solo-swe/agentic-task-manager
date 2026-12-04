## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-04T03:50:00Z · c1
  Mostly good, but it seems we are missing some links, like clicking on the Progress popup links. Is there a smarter way to understand that we are staying in the same page vs going out, like matching url prefix or something? Can you test the idea?
  - **claude:c8e6a7cf** · 2026-12-04T04:24:56Z · c2
    Tested it, in f512e97. Three rules, run against 14 kinds of links atm has (what each should do, then whether each rule gets it right):

    | Link | Should | Before | Prefix | Same page |
    |---|---|---|---|---|
    | a filter, a task's details over the board | stay | ok | ok | ok |
    | Board → List | stay | ok | **wrong** | **wrong** |
    | a review → its Diffs | stay | ok | ok | ok |
    | Progress popup → Progress tab | leave | **wrong** | ok | ok |
    | Progress popup → Blocked, from the List | leave | **wrong** | ok | ok |
    | Progress popup → Blocked, from the board | leave | **wrong** | **wrong** | **wrong** |
    | board → Inbox; Timeline → a sprint's board | leave | **wrong** | ok | ok |
    | Code Reviews list → a review | leave | ok | **wrong** | ok |
    | All projects → a project | leave | ok | **wrong** | ok |
    | a review, a task page, another project | leave | ok | ok | ok |

    - **A URL prefix** catches the missing links, but a deeper path is often an item, not the same page: a review from the Code Reviews list, a project from All projects.
    - **The same page** is right with one change: the page is the sidebar's item (Board, List and Dependencies are Tasks; Progress and Agents are Analysis; a review's sub-tabs its one page). So the rule is now: a frozen tab is its scope, its item and the item's own page (a task, a document, a review); a step that changes any of them leaves (`frozen.ts`, 29 cases). It's the tab-focused tab's own unit, so it fits there, and freezing is tab-focused only now (ATM-892).
    - **One case no URL can tell:** the popup's Blocked / In progress on the board you're on. The status filters aren't in the address, so its address is the board's own. So the popup's links say they are links (`navigate(…, { link: true })`, `selectTab(…, { link: true })`): a frozen tab opens them in a new tab even to its own page, and their filters apply there.

    One limit, from before: the status filters are kept per project, not per tab, so after *In progress* opens in its new tab, the frozen board shows that filter too when you go back to it. Making filters per tab (or putting them in the address) would be its own task; say if you want one.

    e2e (both engines): from a frozen board, the popup's Progress tab and In progress each open a new tab, shown, the board where it was.
    - **Hakan Serce** · 2026-12-04T06:34:47Z · c3
      So, we are going to use same page + links for cases that doesn't fall into this model. Two questions: are there other links like this? Also how does this affect (I hope not at all) the project-focused view?

      Also, on the per project filters, with tab-focused layout, this definitely doesn't work. Changing a filter on one tab resulting in the same change applied to other tabs of the same project doesn't make sense. What if we drop these project level filters idea completely. What functionality do we loose? Earlier it was useful when we didn't have sprints especially, we didn't want to keep applying the same filter again every time we close and open the app, I believe. Now, I don't remember the last time I needed anything like that, an active sprint solves most of those problems. Anyway, let's still do the due dilligence and compile the list of things that change when we change that.
      - **claude:c8e6a7cf** · 2026-12-04T06:36:02Z · c4
        **Other links like this.** I went through everything that changes the filters, the search or a tab's setting outside the page's own controls. One more besides the Progress popup:

        - **The project Overview's status counts** (`ProjectTab` → `showStatus`): they set the Status filter, clear the rest, then go to the List. From a frozen Overview that leaves (another item) and opens a new tab, but the filters are changed first, so the frozen tab's project gets them too. It needs the same treatment: go first, as a link, then filter.

        The rest are the page's own controls and stay as they are: the scope bar's sprint picks, the filter popup, the search, the Progress tab's component rows and its sprint focus, Clear filters. Everything else that goes somewhere is an address already (the Timeline's sprints and releases, All projects' cards and "+ N more", reviews, tasks, documents), so the same-page rule decides it.

        **Project-focused: not at all.** `link` is read only on the frozen branch, and project-focused can't freeze. Its own rule (a project's tab is reused) sees a link to its own project as this tab, so it is the plain step it was; a link to the view shown is no step at all. Unit tested (`navigation.test.ts`), and the browser and project-focused specs pass unchanged (`widgets.spec` runs the popup's links).

        **Dropping the per-project saved view: what changes.** Today one view is kept per project, in the browser's storage: it survives a restart, and every tab and window of the project shares it. (Separately, the window has one dashboard state, so two tabs of a project share their filters even while nothing is saved.) What it holds:

        | What | Today | If dropped |
        |---|---|---|
        | Sprint filter | saved, and in the address (`?sprint=`; a link's wins) | the address only; a project opens on the active sprint (the default) |
        | Release, Component, Type, Status, Priority, Stage, Label, Agent filters | saved | gone on restart, a new tab and a project switch |
        | The search | saved | the same |
        | Board: group by sprint, show skipped, show all done | saved | back to the defaults on restart |
        | List: sort, group by, show closed | saved | the same |
        | Progress tab: the sprint focused, closed sprints filter, range | saved | the same |
        | Dependencies: filtered, dim done, auto-fit, its zoom and pan | saved | the same |
        | Agents: the time window, live | saved | the same |
        | Activity popup's range | saved | the same |
        | Settings ▸ *Reset view* | resets all of it | goes, or resets the options below |

        What you'd lose: a project opening as you left it (filters and options) after a restart. With an active sprint as the default, the filters part matters little, as you say; the options (sort, group by, show skipped, graph and agents settings) are more like preferences, and losing them on every start would be felt.

        **What I'd propose:** split it.
        - **What you're looking at is the tab's:** the filters and the search go into the address, as the Sprint filter already is (`?status=blocked&label=ux&q=…`). Each tab has its own, Back walks them, a link carries them, a new tab starts clean on the active sprint. The Progress popup's and the Overview's links become real addresses (`/kanban?status=blocked`), so ⌘-click and Copy Link work on them too; in a frozen tab they still need `link` (same page, other query), but the filters no longer touch the frozen tab.
        - **How you like to see things stays kept**, per project as now (or for all projects): board, list, Progress, Dependencies, Agents and Activity options. Changing one in one tab changing it in the others is what you'd expect of a preference.
        - *Reset view* resets those options; the filters reset with *Clear filters*.

        That is its own task (the address format in `address.ts` and the API doc §2.7, the filter state per tab, the saved view without filters and its migration, the two links, tests). Say if you want it, and whether the options stay per project or become global.
        - **Hakan Serce** · 2026-12-04T06:48:09Z · c5
          I see separate concerns here:
          1- it doesn't look like we are missing anything if we let go, but I would like to test this a bit, and we can bring it back if it hurts in any way.
          2- making filter/search part of the url is a good idea, let's do it.
          3- I don't expect changing one filter/search on one tab to change another tab at all, it would be very confusing. And maybe it is already sometimes, not sure.
          4- on a frozen tab, we need to make sure that if page stays there (switching tabs, a search/filter change, a popup)  it is fine, if moving to another page then we open a new tab and jump to that. Let's make sure the link approach mentioned above follows this closely.

          If we are aligned, give me a plan. What are we fixing as part of this task, and what needs additional tasks?
          - **claude:c8e6a7cf** · 2026-12-04T06:48:50Z · c6
            Aligned. One correction to what I did, from your point 4: a filter change on the page shown stays in the frozen tab, so the Progress popup's *Blocked* on the board you're on stays too (a filter change, the same page). The `link` flag forced it into a new tab: it goes. Only the page decides, with no exceptions.

            And on 3: yes, it happens today. The window has one dashboard state, so two tabs of the same project share their filters and search, saved or not.

            ## In this task (ATM-890, round 3)

            1. **The same-page rule stays as round 2 made it** (scope, the sidebar's item, the item's own page): switching tabs, a filter, the search, a sub-view (Board, List, Dependencies), what opens over the page (details, the viewer, a popover) stay; another page opens a new tab, shown.
            2. **The `link` flag goes** (`navigate`, `selectTab`, the layout's taker, its tests). The Progress popup's links and the Overview's status counts become plain steps to their pages: *Progress tab* from the board, another page, a new tab; *Blocked* on the board, the same page, in place; *Blocked* from the List, the same page (Tasks), in place, the Board shown; the Overview's counts to the List, another page, a new tab.
            3. **Those two go first, then filter**, so in a new tab the filter is set after it opens. Until the next task, the filters are still the project's (point 3), so the frozen tab still sees them; said in the review's notes and the Help line about freezing, not hidden.
            4. e2e: the cases of item 2 in a frozen tab, each way.

            ## A new task: the filters and the search are the tab's, in the address

            - **In the address**, as the Sprint filter already is: `?status=blocked&label=ux&q=…` on the Board, the List and the Dependencies (and the Progress tab's own filters), read and written by `address.ts`; the API doc §2.7 and `PAGE_PATH`'s query rules. Each tab has its own; a switch of tab shows that tab's; Back walks them; a link and Copy Link carry them; a new tab starts on the active sprint, nothing else.
            - **The dashboard state follows the address** on every step and tab switch, instead of holding one set for the window: no filter or search ever crosses to another tab (your point 3), and a frozen tab's filters are its own.
            - **The Progress popup's and the Overview's links are real addresses** (`/kanban?status=blocked`): ⌘-click and Copy Link work on them, and they set nothing before they go.
            - **The per-project saved view goes, on trial** (your point 1): no filters, search or options kept across a restart. The display options (Board's group by sprint and show skipped, the List's sort and group, the Progress tab's sprint and range, Dependencies' settings, Agents' window, the Activity range) become the tab's too, in memory: kept while the tab lives (over a reload), back to the defaults in a new tab or after a restart. Settings ▸ *Reset view* goes. A note in the CHANGELOG and What's new, so it is easy to bring back if it hurts.
            - Tests: `address.ts` round trips, two tabs of one project with different filters, Back through filters, a frozen tab's filters untouched by another tab, the popup's links as addresses, an old saved view ignored.

            I'd do it right after this task, in this sprint. Say yes and I'll make round 3 here and create that task.
            - **Hakan Serce** · 2026-12-04T06:52:53Z · c7
              sounds good, share the new task link
              - **claude:c8e6a7cf** · 2026-12-04T06:58:24Z · c8
                The new task: **ATM-894**, *Filters and search are the tab's, in the address; the per-project saved view goes* (UX Improvements, P1, after this one). It holds the plan's second half as written in c6.

                Round 3 is in (8b2e70b), as planned:

                - **Only the page decides.** The `link` flag is gone (`navigate`, `selectTab`, the layout's taker, its test).
                - **The Progress popup and the Overview's status counts go first, then filter.** In a frozen tab:
                  - *Progress tab* from the board: another page, so a new tab.
                  - *In progress* on the board: a filter on the page, so it stays in place.
                  - The Overview's counts: the List is another page, so a new tab, with the filter set there.
                - **The Help line** says what stays in a frozen tab (its views, filters, search, a popup), and that a project's filters are still shared by its tabs, until ATM-894.
                - **e2e** (both engines) covers those three cases.

                The checks pass, and so do the unit tests (2,764) and the functional suite (753, Chromium and WebKit).
