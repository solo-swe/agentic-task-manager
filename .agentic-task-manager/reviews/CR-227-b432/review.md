+++
id = "01a232a5-7cd4-7405-ad6d-e446515fb432"
number = 227
title = "A polished timeline strip on the Overview, with a link to the Timeline"
status = "approved"
tasks = ["ATM-828"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:27:15Z
updated = 2026-12-01T18:21:02Z
+++

The Overview's *The last 14 days* card, redrawn: no more fat day blocks, and a link instead of a hidden click.

## What you see
- **Header:** the title, the two weeks summed with a color key (■ N started ■ M done), and an **Open the Timeline ›** link on the right (to the Timeline at those two weeks; ⌘-click opens it in a tab of its own).
- **Sprints:** thin bars with an accent edge and the name inside; releases as small diamonds on them.
- **Tasks per day:** a pair of narrow columns per day (started, done) with rounded tops, on a baseline, sized by the busiest day's larger count.
- **Axis:** a tick at each midnight, the Mondays dated and a dashed guide up through the chart, *Now* at the right end.
- The picture is no longer a button: screen readers hear it as one image with the same summary.

## Checks
Check, unit tests (2,422; the strip's: the link and ⌘-click, the summary, the ticks), the full e2e (697). I couldn't look at it in a browser here: worth a look on a real project.
