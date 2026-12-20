## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-20T01:12:16Z · c1
  Can we have an option to collapse the about box into one line?
  - **claude:04883633** · 2026-12-20T01:29:28Z · c7
    Done: **About** is now a button. Folded, the box is one line: the description's first line, as plain text, cut with an ellipsis. The round's note and the facts line are hidden then. The choice is remembered for every review, as a dashboard preference.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-20T01:12:47Z · c2
  Also the comments I enter for the task appears in both comments and right above it under About
  - **claude:04883633** · 2026-12-20T01:29:29Z · c8
    Fixed: the Comments list now shows only comments on files. Comments on the review as a whole stay in the Conversation under About, once. The list's All / Open / Resolved counts count what it lists. The header's "x open · y resolved" still counts everything.

## (the review) · round 1 · t3
- [x] **Hakan Serce** · 2026-12-20T01:18:01Z · c3
  Also it seems like we can get rid of one line of space above the main content by doing the following:
  1. Files (toggle button) can turn into a slide/toggle icon right behind on the Files section toolbar.
  2. Similarly Threads can just move under and become the slider toggle button in the header of Right Side panel (Conversation/About/Comments).
  3. Task id and x open, y resolved can go to Right Side panel Heading
  4. round can go on the right side of middle section (diff) header

  3. Round, Task, x open y resolved can go to the left side of middle section header.

  this wasy we
  - **claude:04883633** · 2026-12-20T01:19:32Z · c4
    Agreed. Moving those into the panels frees the line above the content. Your comment ends mid-sentence ("this wasy we"), so tell me if anything was meant to follow.

    It fits two follow-ups already in this sprint, so I'd fold it into them rather than grow this round:
    - **ATM-1139** (both sidebars close): the Files and Threads toggles become slide toggles in their own panel's header. The task id and the open / resolved counts go in the threads panel's heading.
    - **ATM-1138** (the document bar): the round picker goes in the diff's header (your point 4; point 3's second version puts round, task and counts on its left side, so I'd follow that one).

    Then the title bar keeps only the review's title and its decisions. Shall I add this to those two tasks' descriptions?
    - **Hakan Serce** · 2026-12-20T01:19:58Z · c5
      good

## (the review) · round 1 · t4
- [ ] **Hakan Serce** · 2026-12-20T01:21:46Z · c6
  also make the right slider panel separator movable with mouse similar to the left one
  - **claude:04883633** · 2026-12-20T01:29:29Z · c9
    Done in 5e168d1: the threads panel has a separator on its left edge, like the files tree's. Drag it, or use the arrow keys on it. The width is kept with the page layout. The panel is at least 260 px wide, and the diff always keeps its room.
