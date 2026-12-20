# ATM-1135: approving waits until every comment is resolved, again

This checkout's atm (`target/debug/atm`, with the dashboard built into it) served a project in git through `atm _serve`,
on a private state folder. The page ran in Chromium (Linux). Its reader was the project's git user (`atm test`), the
reviewer of CR-1. An agent opened CR-1 for T-1's change, a one-line edit. Every step outside the page was made with
atm's own commands.

| | What was done | Result |
|---|---|---|
| 1 | CR-1 is waiting, with the reviewer's comment c1 open | The title row offers *Submit review*, not Approve. |
| 2 | *Submit review* opened | Comment, Request changes, Close review and Skip task are offered. Approve is disabled, and the reason is under it: "CR-1 can't be approved while comments are open: c1". |
| 3 | `atm review submit CR-1 --approve` | Refused with the same message: "atm: CR-1 can't be approved while comments are open: c1". |
| 4 | The agent replies to c1 and the reviewer resolves it (`atm review reply`, `atm review resolve`) | Approve is back in the title row, enabled. |
| 5 | Approve pressed | CR-1 is approved and T-1 is approved too (in review, `review_state` approved). Comments show 0 open and 1 resolved. |

![1: A comment open: Submit review](01-a-comment-open-submit-review.png)
![2: Approve blocked, saying why](02-approve-blocked-saying-why.png)
![3: Every comment resolved: Approve offered](03-every-comment-resolved-approve-offered.png)
![4: Approved](04-approved.png)

## Tests

- atm-review, the rules and their table:
  - approval is refused while a top-level comment is open, and the message names the open comments;
  - the user's top-level drafts count as open ("d1, d2");
  - an override of who may decide doesn't override the open comments;
  - after a round, approval is refused until each comment is resolved.
- atm-lib:
  - the page's `can.approve` counts the reader's top-level drafts as open ("d1 (your draft)"), while Request changes
    stays allowed;
  - a decision sent with drafts is refused before any draft is sent, and every draft is kept;
  - a task's approval through its review is refused while a comment is open, and the task stays waiting.
- CLI:
  - `atm review submit --approve` is refused naming c1, then succeeds once c1 is resolved;
  - the suite's review lifecycle (`tests/scripts/reviews/lifecycle.test.mjs`); the whole suite passes.
- Dashboard:
  - ReviewPage's component tests;
  - e2e: Approve is disabled with its reason while comments are open, and every decision goes through *Submit
    review*'s form (Comment with drafts, Close, a refused draft).
