+++
id = "01a2324c-8c7b-734c-9b09-43bb8c36d4e4"
number = 224
title = "All projects’ Timeline"
status = "approved"
tasks = ["ATM-818"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T15:50:07Z
updated = 2026-12-01T18:07:19Z
+++

All projects' Timeline (`/timeline`), Analysis's third sub-tab beside Progress and Agents (docs/timeline-design.md §3).

## What you see
- **Open tasks** on top: the projects shown, their open tasks summed day by day (from their summaries, as the Progress tab's burndown), a line on the same time axis, its highest count at the lane's top-left.
- **A lane per project**, in its color (ATM-795): its sprints as boxes (dashed when planned) and its releases as diamonds, nothing else. Hover names the project first (`LFB · Sprint Pages: …`).
- **The project filter** (the Board's, ATM-796) is in the toolbar: it chooses the lanes and what the line sums, in the address (`?hide=`) as on the Board.
- **A project's name** opens its own Timeline at the same window; a sprint opens its project's Board on it, a release the sprint it closed (else its Progress).
- Zoom, pan, the pointer line, the presets and the window in the address work as on a project's Timeline.

## How
- The project page's frame (window, loading, strips, zoom and pan, pointer, axis) moved to `TimelineFrame.svelte`, shared by both pages; each page gives only its lanes. The frame hands the lanes a fixed object whose getters read only what each lane uses, so a pan still redraws no event.
- Each page keeps its layout per answer, so a window change doesn't lay every event out again. That kept a year's window at 43 ms (the refactor had made it 110 ms before I added it). Panning a month of 1,400 dots: median 34 ms, slowest 53.
- `/timeline` is a page in atm serve (`pages.rs`), the dashboard's page list, the e2e server's, and the app's `atm://` links.

## Worth a look
- The open-tasks line uses the summaries' daily figures, which run from each project's first task to today, so it never asks atm for more as you pan.
- The All page reads atm's All route without a bucket (it has no tasks to sum).

## Checks
Check, unit tests (2,406, new: the All page's component tests, the loader, `burndownPath`, `keepingWindow`, page paths), the full e2e (696, with three new All specs), clippy, the app's link tests.
