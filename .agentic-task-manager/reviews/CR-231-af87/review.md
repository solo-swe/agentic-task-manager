+++
id = "01a2331e-4bb4-72e9-84f8-24fe94bdaf87"
number = 231
title = "All projects' List draws its tasks as a project's List does"
status = "approved"
tasks = ["ATM-832"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T19:39:13Z
updated = 2026-12-01T19:48:46Z
+++

All projects' List draws its tasks as a project's List does: cards, not short rows.

## What you see
- **A card per task,** in the project List's grid (`.task-grid`, `.task-card`):
  - the key on the left;
  - the name, then its chips: the project's chip, the sprint, the type, its column's state (To Do, In progress…, in that kind's colors), the priority, the labels;
  - who and when on the right, as the board says them: who works on it and since when, how long it waits, when it was done, what it waits for.
- The card's left edge in its kind's color, done ones faded, as a project's cards are.
- Grouping by column, the search, *+ N more* and opening a task's details are as before.

## What it can't show
All's tasks come from each project's summary, which carries no description, notes or dependencies' links. So those parts of a project's card stay out: no excerpt, no note line, no *needs:* links.

## How
- The cards use the project List's classes and markup, not its component: `TaskCard` reads a whole task from the one project shown.
- The board's state line (who, since when, waiting, done) moved to `allboard.ts` (`cardStatus`); the board and the List share it.

## Checks
Check, unit tests (new: `cardStatus`'s cases), the full e2e (705; the List test checks the card's parts).
