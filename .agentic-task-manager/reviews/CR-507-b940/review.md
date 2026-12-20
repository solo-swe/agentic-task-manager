+++
id = "01a292be-d287-7228-8eb5-b1e1825db940"
number = 507
title = "atm review adopt: taking a task takes its review"
status = "approved"
tasks = ["ATM-1156"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T09:18:28Z
updated = 2026-12-20T09:21:32Z
+++

`atm review adopt CR-7` makes whoever runs it the review's worker; `--orphaned` takes every open review no one listens to whose tasks no one else holds. Taking a task (start, `loop next --claim`) takes its open reviews the same way (ATM-1155's take, now one function).

What to check:
- **The take is recorded** on the review: `worker` is now `{by, from, at}` (`review.md`: `worker`, `taken_from`, `taken_at`), and each live task gets a note "CR-1 taken over by X from Y". Only the last take is on the review; the notes keep the history.
- **The read position carries over** (`review_listen/cursor.rs` `carry_cursor`): the taker's watch and inbox start the review with the old worker's seen keys and status, so a comment the old worker never read is told to the taker.
- **The old worker is told**: a new watch event, `CR-7 (T-1): taken over by X`, on its watch (at once if it runs) or its inbox.
- **Refusals**: a live review, an ended one, your own.
- `atm review show` names who answers it, whom from, since when, and whether they listen.
- The scenarios' setup now names the scenario's own state folder where the cursor matters (setup commands otherwise share the suite's).

Known gap: an old worker that never watched has no cursor; its first watch starts after the take and doesn't tell it.
