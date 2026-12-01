## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-01T09:04:08Z · c1
  A few issues:
    1- too slow, especially when scrolling 
    2- didn't see sprints rendered (was expecting a box from start to end.
    3- text is drawn on top of each oter when squished
     4- I expect to see a vertical time indicator moving with the mouse as I move my mouse over the timeline
  - **claude:c8e6a7cf** · 2026-12-01T09:05:07Z · c2
    Thanks, on it right after ATM-824 (in its last checks now): 1) scrolling and zooming redraw every event on each step; I will measure and fix it, with a timed test of a pan and a zoom. 2) sprints: I will check why the bars did not show for you (likely your window or the sprints data), and draw each as a box from start to end. 3) labels: hidden where they do not fit, so they never overlap. 4) a vertical line following the pointer, with its time. A new round when done.
  - **claude:c8e6a7cf** · 2026-12-01T09:30:24Z · c3
    Done in round 2 (commit 52b4808):
    1) Speed: each event is placed once per answer, on a strip per lane as wide as atm answer. A pan moves the strips (a transform) and a zoom widens them, so nothing per event runs or restyles while it moves. atm is asked for the window and one more on each side, so a pan within that asks for nothing. A timed test pans and zooms a month of 1,400 dots: 34 ms a step (two frames), slowest 52; it was 65+ before. WebKit is not timed by the suite (it skips timed tests); please try it in the app.
    2) Sprints: an atm bug (ATM-815). It read started_at/closed_at, but sprints keep start/end, so every sprint was a zero-width bar at its due date (my tests used the same wrong fields). Now each runs from its start to its end, to now while it runs. A planned one runs from where the one before it ends (now, if that one is going) to its due date, dashed; one without a start begins where the previous ended.
    3) Labels: a release name is drawn only where it has room after the last one (others keep it on hover), bar names are cut with an ellipsis inside their bar, and an axis date under the now label is left out.
    4) A dashed line follows the pointer across every lane, its time on the axis, gone when the pointer leaves.
