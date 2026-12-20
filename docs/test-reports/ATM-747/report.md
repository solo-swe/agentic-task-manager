# ATM-747: Close a waiting review from its page — test report

Tested on 2026-12-18 on Linux, in the built dashboard (`pnpm run build:page`) under Playwright, Chromium, 1280 × 760,
light and dark, on the e2e fixture's CR-2, a waiting review of T-001, read by a reviewer.

## Close on a waiting review

*Finish your review* offers Close review beside Comment, Request changes and Approve. Before, Close showed only on a
live review. It needs the summary, which becomes the reason.

| Light | Dark |
| --- | --- |
| ![Close on a waiting review, light](light-1-close-on-waiting.png) | ![Close on a waiting review, dark](dark-1-close-on-waiting.png) |

The option above the buttons rejects the review's task in review along with the close (`--reject-tasks`). It is off by
default, and says "its tasks in review" when the review has several.

| Light | Dark |
| --- | --- |
| ![The option checked, light](light-2-reject-checked.png) | ![The option checked, dark](dark-2-reject-checked.png) |

atm's answer is shown: the review closed, no decisions left, Reopen offered.

| Light | Dark |
| --- | --- |
| ![Closed, light](light-3-closed.png) | ![Closed, dark](dark-3-closed.png) |

## In the tests

- Component tests (`ReviewPage.component.test.ts`), each from atm's `can`, never the page's own rule:
  - a reviewer and the author of a waiting review: Close, with why, and the option;
  - closing without the option: the tasks are left alone;
  - a review of several tasks: the option names them all;
  - someone else, and a decided review: no Close and no option;
  - a review of no task: Close without the option;
  - a live review: Close, without the option.
- Unit (`review-changes.test.ts`): the close sends `reject_tasks: true` with the option, over HTTP and in the app.
- e2e (`reviews.spec.ts`): closing a waiting review sends why and the rejection, then shows it closed. The table of
  what each status offers now has Close on waiting and changes-requested reviews too, as atm allows a reviewer.

## Checks run

- svelte-check, ESLint, Prettier: clean
- the reviews spec in Chromium and WebKit: 148 passed (one failure in the new test was a locator that matched a
  comment's Reopen too; fixed)
- the unit, integration and checks suites: passed
