+++
id = "01a23252-910a-7035-9caa-6b868487afff"
number = 225
title = "The last two weeks on the project’s Overview"
status = "approved"
tasks = ["ATM-819"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T15:56:41Z
updated = 2026-12-01T18:07:33Z
+++

The project's last two weeks on its Overview (docs/timeline-design.md §5): a card, *The last 14 days*, between the project's name and its Information and Stats.

## What you see
- **One strip, no lanes:** the sprint bars on top (the one going runs to now; one that started earlier is cut at the left edge), the releases as diamonds, and under them a bar per day of the tasks started and done, sized by the busiest day.
- **Only what happened:** a planned sprint or release (from now on) isn't drawn; the Timeline shows those.
- **A click opens the Timeline at those two weeks** (`?from=…&to=…`), a step Back returns to the Overview. Hover names a sprint, a release or a day; a screen reader hears one line: how many tasks started and were done, the sprint, the releases.

## How
- atm's Timeline route for the two weeks to now, the tasks per day (`bucket=day`), asked again once a minute while the Overview is open (a 304 while nothing changed).
- No sprint card exists on the Overview yet, so the strip is a card of its own above the two columns.

## Checks
Check, unit tests (2,417; new: the strip's component tests, `recentWindow`), the full e2e (697, a new spec of the strip and its click).
