+++
id = "01a2736e-459b-76fe-b92d-3c185a25b515"
number = 380
title = "A comment being written is kept as a draft when other lines are picked"
status = "approved"
tasks = ["ATM-1047"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T07:22:16Z
updated = 2026-12-14T08:09:39Z
+++

A comment being written on a diff's lines was thrown away when other lines were picked (a click on another line's number or +, or text selected in the rendered view). Now what was written is added to the review as a draft at its own lines, as *Add to my review* would, and the box opens empty at the new lines.

**To check**
- `DiffView.svelte`'s `keepAsDraft()`: an empty box keeps nothing, Shift-press only extends the pick, Cancel still throws the text away, and where drafts can't be kept (an ended review) nothing changes.
- The test report with screenshots: `docs/test-reports/ATM-1047/report.md`.
- Not changed: a click that picks no lines leaves the box open, as before. Leaving the page already kept the text (ATM-883), and a reply box never closed on a click elsewhere.
