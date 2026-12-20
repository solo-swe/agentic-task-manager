## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-20T01:12:16Z · c1
  Can we have an option to collapse the about box into one line?
  - **claude:04883633** · 2026-12-20T01:29:28Z · c7
    Done: **About** is now a button. Folded, the box is one line: the description's first line, as plain text, cut with an ellipsis. The round's note and the facts line are hidden then. The choice is remembered for every review, as a dashboard preference.
    - **Hakan Serce** · 2026-12-20T02:44:46Z · c18
      1 line looked ugly, make it collapsible to 3 lines under About (4 in total) with the sticky header on my other command, this goes up and sticky header stays, so it would work.
      - **claude:04883633** · 2026-12-20T03:03:48Z · c19
        Done in 6967515. Folded, About is now its heading plus the description's first three lines (four in all), cut at the third. The one-line summary is gone. The round's note and the facts stay hidden while it is folded, so the sticky header carries the rest.

        The three-line limit is a height (three lines at the text's line height) as well as a line clamp. The Markdown renderer's wrapper turns the clamp off, which is why it showed more than three lines before. The e2e test checks the folded height is three lines and the opened one is all of it, in Chromium and WebKit.

## (the review) · round 1 · t2
- [x] **Hakan Serce** · 2026-12-20T01:12:47Z · c2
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
      - **Hakan Serce** · 2026-12-20T03:45:01Z · c22
        do it here, and update those tasks
        - **claude:04883633** · 2026-12-20T03:45:38Z · c23
          Will do, in the next round of CR-487 with c15's range picker:
          - Files becomes a slide toggle at the right of the files sidebar's toolbar; Threads one in the threads sidebar's heading.
          - The round range, the task and *x open · y resolved* go on the left of the diffs' header.
          - The title bar keeps the title and the decisions; the line above the content goes.

          ATM-1138 and ATM-1139 are updated: their parts of this are dropped, and they say it is ATM-1136's.
          - **Hakan Serce** · 2026-12-20T03:57:53Z · c24
            Can you move "Round N.. Round M" and task ID to the top title bar Before Poke the agent, and poke the agent can align right and just be the icon with the text in tooltip
            - **claude:04883633** · 2026-12-20T04:05:11Z · c25
              Done in round 7 (733377e), with c22's layout:

              - **The title bar is one row:** the title, where the review stands, then the round range and the task, then the poke and the decisions. The poke is its bell icon alone, at the right before Request changes, with its words in the tooltip.
              - **The range** (c15): `Round 3 .. baseline`, or `Round 3 .. Round 2` against an earlier round. Each end is a subtle button that opens the rounds, each with its note's first line and who made it; the start's list ends with the baseline. An end that can't be is listed, disabled, and a new end at or before the start goes back to the baseline. The address keeps `round` and `against` as before.
              - **Files** is a slide toggle at the right of the files sidebar's header, and **Threads** one at the top of the threads sidebar. Once a sidebar is closed, its toggle sits at that edge of the diffs' header, so it opens again from where it went.
              - *x open · y resolved* is at the left of the diffs' header, with the document's tools on its right.

              ATM-1138 and ATM-1139 were narrowed as c23 said. Screenshots in docs/test-reports/ATM-1136/: `page-*.png`, `round-menu-*.png`, `range-start-*.png` and `panels-closed-*.png`.
              - **Hakan Serce** · 2026-12-20T04:07:02Z · c27
                can we also get rid of 1 open 5 resolved on the moddle heading, it is already there next to Conversation heading
                - **claude:04883633** · 2026-12-20T04:10:04Z · c28
                  Done in round 8: *x open · y resolved* is gone from the diffs' header. The counts are now in the Conversation heading's All | Open | Resolved filter only, and in the Threads toggle's count while the threads are closed. The diffs' header holds only the Files toggle once the files are closed, with the document's tools on its right.

## (the review) · round 1 · t4
- [x] **Hakan Serce** · 2026-12-20T01:21:46Z · c6
  also make the right slider panel separator movable with mouse similar to the left one
  - **claude:04883633** · 2026-12-20T01:29:29Z · c9
    Done in 5e168d1: the threads panel has a separator on its left edge, like the files tree's. Drag it, or use the arrow keys on it. The width is kept with the page layout. The panel is at least 260 px wide, and the diff always keeps its room.
    - **Hakan Serce** · 2026-12-20T01:34:36Z · c10
      why is right separator different from left. right is double line, left is single line.  isn't there a more polished slider, we can use that for both?
      - **claude:04883633** · 2026-12-20T01:36:39Z · c11
        Fixed in 1643e38. Both splitters are now one component style: a single hairline in the middle of the strip, with the panes' backgrounds on either side. Under the pointer, with keyboard focus or while dragging, it widens to a 3 px accent bar. Before, the left one drew its line on the tree's side and the right one on the threads' side, so they looked different.

        Screenshots: docs/test-reports/ATM-1136/splitters-light.png and splitters-dark.png (at rest), and splitter-hover-light.png and splitter-hover-dark.png (the threads splitter under the pointer).

## (the review) · round 3 · t5
- [x] **Hakan Serce** · 2026-12-20T01:36:57Z · c12
  Can we move All|Open|Resolved toggle next to Convesation heading?
  - **claude:04883633** · 2026-12-20T01:43:09Z · c13
    Done in 0d3f989. The All | Open | Resolved toggle now sits on the Conversation heading's line, and it is the only one: it filters the threads panel as a whole, both the conversation and the comments on the files. Its counts cover every thread. Each list says when nothing matches, for example "Nothing open on the review as a whole." and "Nothing resolved on the files yet." I also made the toggle a little more compact so it fits beside the heading at the panel's default width. In the narrowest panel it wraps under the heading.

    Screenshots: docs/test-reports/ATM-1136/conversation-filter-light.png and conversation-filter-dark.png.
    - **Hakan Serce** · 2026-12-20T01:45:08Z · c14
      this is good, but can we make it a sticky header of the comments section, so it stays on top when I scroll in the comments list?
      - **claude:04883633** · 2026-12-20T01:49:44Z · c16
        Done. The Conversation heading and the All | Open | Resolved filter are now a sticky bar at the top of the threads panel. It stays there while you scroll through the conversation and on through the comments on the files below it, because both lists now sit in the one box the bar heads. The About card scrolls away above it as before.

        Screenshots: docs/test-reports/ATM-1136/threads-sticky-light.png and threads-sticky-dark.png, in a short window with the threads scrolled to their end.

## (the review) · round 4 · t6
- [x] **Hakan Serce** · 2026-12-20T01:49:21Z · c15
  Also, rounds as a single combo box doesn't scale well, we can use something similar to crit, where the range shows on a single line with "<roundN>..<roundM>" or just "roundN" (latter is a shorthand for <roundN>..<baseline>)  <roundX> shows a subtle buttons(not combo) and clicking shows a nice custom popup to choose.
  - **claude:04883633** · 2026-12-20T01:49:56Z · c17
    Agreed, one dropdown doesn't scale to many rounds. Here is what I propose, as part of ATM-1138 (which is already moving the round picker to the diff's header, from c3) rather than this round:

    - The diff's header shows the range on one line: `Round 4 .. Round 2`, or just `Round 4` as shorthand for Round 4 against the baseline.
    - Each end is a subtle button, not a combo. Clicking one opens a custom popover listing the rounds, each with its number, its note's first line, who made it and when. The baseline is listed at the bottom, for the start.
    - An end that wouldn't make sense (a start after the end) is shown disabled. The address keeps the range as it does today, so links and back still work.

    Shall I add this to ATM-1138's description?
    - **Hakan Serce** · 2026-12-20T03:44:10Z · c20
      why not do it here?
      - **claude:04883633** · 2026-12-20T03:44:29Z · c21
        Fair: it replaces the round menu this review added, so it belongs here. I'll do it in the next round of CR-487: the range on one line in the diffs' header (`Round 4 .. Round 2`, or `Round 4` against the baseline), each end a subtle button opening a popover of the rounds (number, note's first line, who and when; the baseline last), impossible ends disabled, the address as today.
      - **claude:04883633** · 2026-12-20T04:05:11Z · c26
        Done in round 7. What the diffs show is now a range on one line, in the title bar (c24): `Round 3 .. baseline`, or `Round 3 .. Round 2` against an earlier round. Each end is a subtle button (text, highlighted on hover) that opens the rounds, each with its note's first line, who made it and when; the start's list ends with the baseline. An end that can't be (a start at or after the end) is listed, disabled; a new end at or before the start goes back to the baseline. The address keeps `round` and `against` as before. Screenshots: `round-menu-*.png` and `range-start-*.png` in docs/test-reports/ATM-1136/.
