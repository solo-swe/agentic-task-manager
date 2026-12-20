# ATM-1074: each project remembers its own tab

Tested on Linux, in Chromium against the build (`pnpm run build:page`), at 1280 × 720. The e2e fixture has three
projects: Standard Project, then two Minimal ones (`second`, `third`), which show under the same name, so the
address tells them apart.

## What was wrong

In the browser, the tab chosen in one project carried over to the next one opened from the project selector: leave
Standard Project on its Task List, open another, and that one opened on its Task List too. In the app, each sidebar
row kept its own tab only while the window lived; after a restart every row started on its first tab again.

## Steps and results

In the browser:

1. Leave Standard Project on its Task List, then open the second project from the project selector. It is opened
   for the first time, so it shows **its first tab, the Kanban**, not the Task List carried over (before the fix: the
   Task List). Leave it on Dependencies, and the third project on its Timeline.

   ![The second project, opened for the first time, on its Kanban](1-second-first-visit.png)

2. Reload the page, then choose each project again from the selector. Standard Project is back on **its Task List**:

   ![Standard Project back on its Task List](2-first-back-on-list.png)

   The second project is back on **its Dependencies**:

   ![The second project back on Dependencies](3-second-back-on-dependencies.png)

   And the third project is back on **its Timeline**:

   ![The third project back on its Timeline](4-third-back-on-timeline.png)

In the app:

3. Leave the second project's row on Dependencies, then restart: the window's tabs are gone, and its rows are made
   again. Click the second project's row: it starts on **Dependencies**, the tab it was last on (before the fix: on
   its Kanban). A project never opened still starts on its first tab.

   ![After a restart, the second project's row on Dependencies](5-app-row-after-restart.png)

## Checks

- Unit: `project-tabs.test.ts` covers the memory:
  - a first visit, a remembered tab, each project apart;
  - a tab the user's view hides now, one atm no longer has, and junk stored;
  - the address it opens on.

  `state.test.ts` covers what the state remembers and how it opens a project:
  - the tab a load, a link or a tab chosen names;
  - nothing for an address naming none, or for All Projects;
  - another project opens on its own tab, and a tab asked for wins.

  `app-tabs.test.ts` covers a new row starting on its project's tab, and a row already there keeping its own;
  `customization.test.ts` covers `shownProjectTabs`.
- e2e:
  - `projects.spec.ts`: three projects left on three tabs show theirs, after a reload too, and a link to a tab
    becomes the project's own;
  - `app.spec.ts`: after a restart, each row starts on the tab it was last on.

  The whole functional suite passes (799). The 69 screenshots run in Docker, in CI.
