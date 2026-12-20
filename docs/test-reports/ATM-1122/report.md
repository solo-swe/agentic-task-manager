# ATM-1122: switching projects shows each project's own tab

Tested on Linux, in Chromium against the build (`pnpm run build:page`), with the e2e fixture's three projects
(Standard Project and two Minimal ones, the second and third rows), 1280 × 600.

## What was wrong

A project reached with no tab named in its address (its row, the first time) took the tab shown before, another
project's. So clicking the projects top to bottom or bottom to top left them on different tabs: the order decided
it. And its tab's title, in the sidebar and the title bar, said *Overview* while the page showed its Kanban.

## Steps and results

1. Click the second project's row: it opens on its Kanban. Choose its Inbox tab.

   ![The second project on its Inbox](01-second-on-inbox.png)

2. Click the third project's row, never opened before: it opens on **its first tab, the Kanban**, not on the Inbox
   the second project was left on (before the fix: on the Inbox). The title bar says *Minimal Project - Tasks*, the
   page shown (before: *Overview*).

   ![The third project opens on its Kanban](02-third-opens-on-its-first-tab.png)

3. Click the second project's row again: it is back on **its own Inbox**.

   ![The second project again on its Inbox](03-second-again-on-its-own-inbox.png)

(The Inbox's "couldn't be read" is the fixture's: it serves no inbox for these projects.)

## Checks

- Unit: `state.test.ts` (each project its own tab, in either order; one not opened yet shows its first; one kept, then
  shown without a tab, its first), `places.test.ts` (the title of an address naming no tab), `customization.test.ts`
  (`firstProjectTab`).
- e2e: `app.spec.ts`, *switching projects in the sidebar: each shows its own tab, top to bottom and back; one not
  opened yet its first*, and the title bar's test now expecting *Tasks*. `app.spec.ts` passes in Chromium and WebKit;
  the whole functional suite passes (780; the screenshots run in Docker, in CI).
