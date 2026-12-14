+++
id = "01a275dc-4391-74c7-af18-574f9c32f1fc"
number = 404
title = "The app writes to a remote project through its machine"
status = "approved"
tasks = ["ATM-1051"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:41:39Z
updated = 2026-12-14T19:21:03Z
+++

The app's changes to a remote project (review comments, replies, decisions, inbox changes) go to its machine, as its reads do, instead of to the app's local command with the page's `<id>@<machine>` ID, which refused them (ATM-1049's F1).

**What to check**
- `send()` in `dashboard/src/lib/api/review-changes.ts`: a remote project's change goes through `remoteRoute` / `remoteFrom` to its machine; a local one as before.
- A change while the machine isn't connected is refused before it leaves; one whose connection drops says it may not have been made, and the page reloads (docs/remote-projects-design.md §5.2).
- Unit tests, the e2e fixture's helpers, and the spec *a change to it* (a comment reaches the machine; refused while it is away).

**Test report:** [docs/test-reports/ATM-1051/report.md](docs/test-reports/ATM-1051/report.md), from ATM-1049's run in the real app against Docker machines: a comment reaching box, and one whose connection dropped (gone killed while paused) saying so and reaching nothing. Round 2 adds the report.

Two things seen there, for you to decide: the dropped write's words show twice (banner and under the comment box), and a comment written from the client shows as the machine's git user.
