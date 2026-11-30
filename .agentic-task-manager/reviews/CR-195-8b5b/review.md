+++
id = "01a229f2-84ef-7570-88d0-92aaa17e8b5b"
number = 195
title = "ATM-795: each project’s colour on the All projects board, with a legend to pick it"
status = "approved"
tasks = ["ATM-795"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T00:54:49Z
updated = 2026-11-30T01:58:11Z
+++

IN-13: on the All projects board each project's cards carry its colour, and a legend names the projects.

**The colour** (`lib/project-colors.ts`). It comes from the palette the sprints and the monograms already use: theme tokens, readable in light and dark. A project gets the colour the user picked; otherwise its own, the colour its monogram has (from its ID). If a project before it by ID already has that colour, it takes the next free one, so the colours are distinct while the palette lasts (8 colours) and come out the same whatever order the projects load in. A pick is kept as picked, even one another project has.

**"From its logo"** is the monogram's colour. An image logo's colours aren't read: that would mean sampling the image and wouldn't give a theme token. Such a project gets the same ID-based colour, and you can pick another. Say if you want image logos sampled.

**On the board:**
- each card has a stripe on its left edge (`.board-card::after`; the hand-drawn theme uses `::before` for its sketch, and the themes' card shadows are left alone);
- the card's project chip shows its monogram in the same colour (`ProjectLogo` takes an optional `color`);
- with two or more projects on the board, a legend above it shows each one's logo, name and swatch. The swatch opens a Bits UI menu with the 8 colours and "Its own colour". The picks are kept per browser in preferences (`projectColors`).

**Tests:**
- unit: distinct colours, the same in any load order, a project keeping its monogram's colour unless an earlier one has it, picks kept even when shared, bad picks ignored, more projects than colours, and the tokens.
- component: each card's colour and its chip's monogram, two projects in two colours, the legend's names and swatches, no legend for one project, and a pick shown and stored.
- e2e: the stripes differ, the legend is in the board's order, and a colour picked from the swatch is kept after a reload.
- The board's existing screenshot (`all-projects-board-*.png`, two projects' cards) will change with the stripe and the legend; it's regenerated in the release task.

Checked: `pnpm run check`, the unit tests (2165), and the full functional e2e. Every functional test passed. **Two timed tests failed in that run because the machine was overloaded** (load average 26–30: a Docker VM using about 6.5 cores, not this work). Every timing in that run was about twice the earlier runs, and neither failing test touches the board: an app tab switch at 205 ms against 200, and a long-review frame at 213 ms. I'll re-run the timed project once the load is down, and add the result here.
