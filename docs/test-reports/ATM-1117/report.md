# ATM-1117: closing a tab returns to the tab you were on before

The built dashboard ran in Chromium (Linux), with the e2e fixture playing the app (`asApp()`). The window came back
with three tabs: the Standard Project's board, its Task List, and its Timeline. The board was shown.

| | What was done | Result |
|---|---|---|
| 1 | The board frozen, then T-004's review link (CR-2) on its card | The review opens in a tab of its own, beside the board and above the Task List. The fixture serves no review, so its page says "no review CR-2". |
| 2 | The review tab's × | The board is shown again. Before the fix, the tab beside the review was shown: the Task List. |
| 3 | The Timeline, then the Task List, then Close Tab twice (e2e) | The first Close Tab shows the Timeline, the tab used before the Task List. The second shows the board. |

![1: the review, opened from the board, beside it](01-review-open.png)

![2: the review closed: the board, not the tab beside it](02-closed-back-to-board.png)

The browser's dashboard has no tabs: a page there is the browser's own tab, and the browser chooses what shows when
it closes.

## Tests

- Unit (`tests/unit/app-tabs.test.ts`), closing the active tab:
  - goes back to the board a review was opened from, not the tab beside it;
  - after switching around, goes to the last used tab still open, Pinned or Open alike, each time;
  - closing another tab changes nothing, and that tab is never gone back to;
  - a reopened tab goes back to the tab it was reopened from;
  - with no tab used yet, goes to a neighbor, and the window's last tab closing says so;
  - after a reload, goes to a neighbor (the order isn't kept);
  - stays within the workspace shown.
- e2e (`app.spec.ts`): board, review, × back to the board; then Timeline, Task List, Close Tab, Close Tab.
