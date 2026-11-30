+++
id = "01a22e40-f968-7583-bada-8b5d308cc483"
number = 203
title = "Design: a timeline view"
status = "changes_requested"
tasks = ["ATM-797"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:58:59Z
updated = 2026-11-30T22:40:10Z
+++

The design draft for IN-15, for review with you: `docs/timeline-design.md`.

- **What's on it:** sprints, releases, tasks, reviews and inbox events in lanes on one time axis, with a line for now and the planned sprints ahead. A project's view, and All projects' (a row per project in its colour).
- **Where it lives:** a third Analysis sub-tab, *Timeline*, at `/projects/<id>/timeline` and `/timeline`.
- **Zoom and pan** as the burndown's (`time-window.ts`), with presets. Zoomed out, tasks become counts per day or week.
- **Data:** atm gathers the events of a window in one request, bucketed, archive included (§4), with a CLI `atm project timeline`.
- **Security:** read only, nothing new that agents act on (§6).

§7 has five questions for you. §8 proposes five tasks.
