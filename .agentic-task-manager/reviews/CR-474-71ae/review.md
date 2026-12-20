+++
id = "01a28e03-08b9-7422-afc2-45240a8671ae"
number = 474
title = "One design for the review page"
status = "approved"
tasks = ["ATM-1146"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T11:14:53Z
updated = 2026-12-19T19:09:20Z
+++

One design for the review page (ATM-1146): [docs/review-page-design.md](docs/review-page-design.md) now holds ATM-913's simpler page **and** ADR-018's screens. `docs/reviews-redesign-ui.md` is gone, and ADR-018 §8 and its other links point to the merged sections.

## Where the two differed: please settle (the doc's last section)
1. **Comments:** ADR-018's comments column with *Open* and *Resolved* tabs becomes the threads sidebar's *Open* | *All*, with ADR-018's statuses on each thread (§5).
2. **Annotations toggle:** moved from the header into the document bar (§3), so the header keeps a fixed set of controls.
3. **What is shown:** ADR-018's *Show* picker and ATM-913's round menu become one menu: a round, a span of rounds, or the whole review (§3).
4. **A refused decision:** hidden when ruled out by role or state; Approve waiting on open comments (ATM-1135) shown disabled with what it waits for (§4). ATM-913 hid every refused decision, and today's page shows them disabled (ATM-723).

ATM-913's open question stays: should any of the Overview's facts stay in the header?

## Section map (old → new)
- Page design: §6 updates → §7, §7 fixed page → §8, §8 keys → §11, §10.N build → §14 (now a table naming each task).
- Redesign: §1 → §3 (files, coloring) and §6 (annotations), §2 → §5, §3 → §9 (live reviews), §4 → §10, §5 → §13.

## Task edits, made once this is approved (they need your go-ahead)
- ATM-1129, ATM-1130, ATM-1133, ATM-1132: their `[UI](docs/reviews-redesign-ui.md) §N` links and `files` entries point to the merged doc (§3, §5, §6, §10).
- ATM-1136 (§10.1 → §14; the round menu is now a round, a span, or the whole review), ATM-1137 (§10.2 → §14), ATM-1138 (§10.3 → §14), ATM-1139 (§8 → §11, §10.4 → §14), ATM-1140 (§6 → §7, §10.5 → §14), ATM-1141 (§7 → §8, §10.6 → §14), ATM-1142 (§8 → §11, §10.7 → §14).

The repository checks passed.
