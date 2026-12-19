+++
id = "01a28aed-bbed-71b2-85e3-7f236deacc62"
number = 453
title = "Review rounds and task branches: why the branch, and what follows"
status = "approved"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:52:45Z
updated = 2026-12-19T01:33:35Z
+++

Your drafts d30 to d49:
- **Live reviews** (d30 to d45, `docs/live-reviews-design.md` rewritten): the current working tree only, against a baseline commit the reviewer can change. They have no rounds, no task and no approval, and end by being closed. Following comments by their line is not special to live reviews: it is ADR-018's anchor. The page applies the working tree's changes on the reader's word, nothing moving meanwhile.
- **The review page** (d47, UI §1): a file tree with *This review* / *Everything in the range*, the diff, and the comments, the outer two collapsible. Coloring this review's lines is optional. An Annotations toggle shows CR, Task and Comment buttons on a hovered line, with popups that open items in a new tab.
- **The code viewer** (d49) is out of the redesign, now backlog task ATM-1128. Line annotations stay for the review page and `atm code annotate`.
- ADR-018: LiveReview, C12, §8, §11 tasks 2 and 6, decisions 5 to 7, and the affected-tasks list.
