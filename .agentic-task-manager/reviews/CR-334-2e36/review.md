+++
id = "01a265d3-2957-7159-96a5-97697b422e36"
number = 334
title = "Waiting times and how long ago in their largest unit"
status = "approved"
tasks = ["ATM-911"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:57:47Z
updated = 2026-12-12T04:50:26Z
+++

**Elapsed times in one unit, the largest one**, rounded down:
- under a minute: *just now*
- under an hour: `12 m`
- under a day: `5 h`
- after that: `3 d`

A wait that read `26 h 13 m` now reads `1 d`.

**One rule:** `elapsedIn(seconds)` in `format.ts` returns `{ count, unit }`, or null for under a minute or no time at all. Each caller words the result its own way:
- `formatElapsed(minutes)`: `12 m`, `5 h`, `3 d`, *just now*
- `formatAgo(iso, now)`: the same, followed by *ago*
- `formatAgoOrDate`: `5 min ago` and so on, the date after 30 days (as before, now on the shared rule)
- the review list's `waitedFor`: *under an hour*, *5 hours*, *3 days* (as before, now on the shared rule)

**Callers that changed** (to the largest unit):
- `waitText` / `waitLine`: the waiting lines on cards and panels (waiting for review, on you, on an agent, blocked, back with its agent).
- `formatAgo`, which is used by:
  - a card's claim (`claims.ts`)
  - a Task List card's *started*, *done*, *created* (`cardfacts.ts`)
  - All Projects' cards, *alice · 3 h ago* and *Done 5 m ago* (`allboard.ts`)
  - a project card's last *done* and its last activity (`ProjectCard.svelte`)

**Callers that didn't change** (they keep `formatMinutes`, because these are durations of work and the minutes are the information):
- a card's *took 35 m* / *35 m so far*, and the details' Duration (`work.ts`)
- Progress and Analysis: the activity deep dive, the time-per-task histogram, the time split bar, the sprint table's pace and estimates
- the Agents tab's medians and bars
- the project tab's agent time
- `projects.ts`'s agent time

**Look at**
- The first hour now reads `59 m` and then `1 h` for the next hour, so the line changes less often.

**Tests**
- `format.test.ts`: `elapsedIn` at each boundary, plus negative, NaN and Infinity. `formatElapsed` and `formatAgo` against one table at 0, 59 s, 1 m, 59 m, 59 m 59 s, 60 m, 61 m, 23 h 59 m, 24 h, 26 h 13 m, 47 h, 48 h, 30 d and 400 d. `formatAgo` also covers a future time and no time. `formatAgoOrDate` adds 61 m.
- `waiting.test.ts`: each boundary in a waiting line (59 m, 60 m, 2 h 10 m, 23 h 59 m, 26 h 13 m, 47 h, 30 d).
- Updated: `claims.test.ts`, `TaskCard.component.test.ts`, and the e2e `kanban.spec.ts` and `v4.spec.ts`.
- e2e kanban, v4, claims, projects, all-projects-board, reviews, cards and list: 205 passed.
