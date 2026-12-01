+++
id = "01a232ee-1608-70e3-8460-9c006ea45595"
number = 230
title = "The timeline strip on All projects' Overview"
status = "open"
tasks = ["ATM-829"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T18:46:33Z
updated = 2026-12-01T18:46:33Z
+++

All projects' Overview gets *The last 14 days* too, above the project cards, drawn as the project's strip is (CR-227).

## What you see
- **The tasks started and done each day,** summed over the projects shown (the Hide inactive choice applies).
- **Each project's sprints and releases** on a row of their own, in the project's color (ATM-795). Hover names them `ATM · Sprint …`.
- **The header:** the two weeks' totals, and **Open the Timeline ›** to All projects' Timeline at those two weeks, with the same projects shown.
- A card of its own look (not `project-card`, which on that page means a project's card).

## How
- The strip's drawing is now `RecentStrip.svelte`, shared:
  - `TimelineStrip` (a project's Overview) feeds it one project's answer, as before; same ids and output, and its tests pass unchanged.
  - `AllTimelineStrip` asks atm's existing Timeline route once per project shown (`bucket=day`, a 304 while nothing changed) and sums the days. No change to atm.
- A test of the needs-you menu at 420px now scrolls the menu into view first: the strip pushes the cards down.

## Checks
Check, unit tests (2,444; new: `AllTimelineStrip`'s five), the full e2e (702; new: All's strip and its link).
