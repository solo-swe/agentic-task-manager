+++
id = "01a232ee-1608-70e3-8460-9c006ea45595"
number = 230
title = "The timeline strip on All projects' Overview"
status = "open"
tasks = ["ATM-829"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T18:46:33Z
updated = 2026-12-01T19:02:32Z
+++

Round 2: your note that the strip didn't say what it shows.

- **Each row names its project:** its key at the row's left, in the project's color. The sprints, the days and the axis line up after that column.
- **A legend under the bar chart:** ■ Tasks started ■ Tasks done. The project's Overview strip has it too.

This round's commit also carries CR-228's fixes (one commit for both; `app.css` has both).

Checks: check, unit tests (2,445), the full e2e (705).
