+++
id = "01a28b8d-fec9-735e-becf-664453d86371"
number = 465
title = "Close a waiting review from its page, its tasks rejected if asked"
status = "approved"
tasks = ["ATM-747"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T23:47:48Z
updated = 2026-12-19T03:31:19Z
+++

Close review now shows on a waiting review, not only a live one, whenever atm's `can` says the reader may close it: its author or a reviewer.

**Please check:**
- **In *Finish your review*:** Close review sits beside Comment, Request changes and Approve. It needs the summary, which becomes the reason.
- **The option** "Closing, also reject its task" (or "its tasks in review" when there are several) sends `reject_tasks: true`, as `atm review close --reject-tasks` does. It is off by default, and is shown only on a non-live review that has tasks.
- **Changes-requested reviews** show Close too, since atm lets a reviewer close any open review. The e2e table of what each status offers changed accordingly.
- **Prettier** reflowed one earlier test in `reviews.spec.ts` (ATM-1115's round notes) that wasn't formatted. The test itself is unchanged.

Test report with screenshots: `docs/test-reports/ATM-747/report.md`.
