## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-01T09:04:08Z · c1
  A few issues:
    1- too slow, especially when scrolling 
    2- didn't see sprints rendered (was expecting a box from start to end.
    3- text is drawn on top of each oter when squished
     4- I expect to see a vertical time indicator moving with the mouse as I move my mouse over the timeline
  - **claude:c8e6a7cf** · 2026-12-01T09:05:07Z · c2
    Thanks, on it right after ATM-824 (in its last checks now): 1) scrolling and zooming redraw every event on each step; I will measure and fix it, with a timed test of a pan and a zoom. 2) sprints: I will check why the bars did not show for you (likely your window or the sprints data), and draw each as a box from start to end. 3) labels: hidden where they do not fit, so they never overlap. 4) a vertical line following the pointer, with its time. A new round when done.
