# ATM-1118: opening what a tab already shows focuses that tab — test report

Tested on 2026-12-18 on Linux, in the built dashboard (`pnpm run build:page`) under Playwright, Chromium, 1280 × 760,
light and dark, as the app (its tabs in the sidebar), on the standard fixture's board.

## ⌘-click, then ⌘-click again

A ⌘-click on T-004's card opens it in a tab in the background; the board stays shown.

| Light | Dark |
| --- | --- |
| ![Opened in the background, light](light-1-opened-in-background.png) | ![Opened in the background, dark](dark-1-opened-in-background.png) |

The same ⌘-click again: the tab already showing T-004 is shown, though the click asked for the background, and no
second T-004 tab opens.

| Light | Dark |
| --- | --- |
| ![Focused, light](light-2-again-focuses-it.png) | ![Focused, dark](dark-2-again-focuses-it.png) |

## Duplicate still copies

Right-click ▸ Duplicate on T-004's tab makes a second T-004 tab, shown.

| Light | Dark |
| --- | --- |
| ![Duplicated, light](light-3-duplicate-copies.png) | ![Duplicated, dark](dark-3-duplicate-copies.png) |

## The other ways of opening, in the e2e tests

- a list row's name ⌘-clicked, its task open in a tab already: that tab shown (`app.spec.ts`, the ⌘-click test);
- a frozen board's review link a second time: the review's tab shown, no fourth tab;
- a Projects row's card again: the task's tab shown; the row's Open in New Tab: a copy;
- a link to a review whose tab has a Submit form half written: that tab shown, the form as it was; Duplicate: a page
  with no form;
- a card's review link, Open in New Tab with the review open already: its tab shown (`kanban.spec.ts`);
- a plain click still opens the page in its own tab, whatever another tab shows.

## Checks run

- svelte-check, ESLint, Prettier: clean
- the unit tests with coverage (2,283), the integration tests (892) and the repository checks (985), all passed
- the whole e2e suite: 801 passed; the 69 screenshot tests fail outside Docker as expected; the one other failure
  (`kanban.spec.ts`, Open in New Tab on an open review) was this change's, its test updated and passing
