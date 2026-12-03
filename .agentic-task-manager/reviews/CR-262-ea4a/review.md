+++
id = "01a23b39-8ba5-7303-9e67-2735749cea4a"
number = 262
title = "Help overhaul design: topics, pictures, search, links from the UI"
status = "open"
tasks = ["ATM-881"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:25:56Z
updated = 2026-12-03T10:02:50Z
+++

The Help overhaul's design, for your review before it is split into tasks (§6 lists them).

The choices to look at:
- **A dialog with topics** (§1), not a page of its own: wider, two-paned, one topic at a time, one Markdown file a topic under `docs/help/`.
- **The topics** (§2): today's sections regrouped, and what is new in each (code reviews, the Inbox, Analysis, Settings, the keyboard, getting started).
- **Pictures** (§3): Mermaid diagrams in the text; screenshots made by a Playwright spec in the screenshots' container, regenerated in the release task, served from `/assets/help/` (not inlined: the page would more than double), with a size budget. `/assets/` takes `.webp`, which updates the security doc in that task.
- **Search** (§4) and **`?` links** from the controls (§5), checked so a link never points nowhere.
