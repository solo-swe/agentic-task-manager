## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-02T16:07:47Z · c1
  what about the ui issue reported. the popup doesn't even keep open
  - **claude:c8e6a7cf** · 2026-12-02T16:14:42Z · c2
    Still on it. I can't make it close outside the real app: in the e2e harness (Chromium and WebKit, tab-focused, the app's commands mocked) the form opens, stays, is drawn and takes clicks. I added a hit test to the spec, and it passes. So the cause is something only the real window has. Four details would point me at it: (1) Is it the **Submit review** button (with drafts), the **chevron beside Approve**, or both? (2) Does it close **when you let go of the mouse**, or on its own a moment later? (3) Is this a build of `dev/0.47.0`, or the installed 0.46.0? (4) Is the sidebar open or closed, and is the window the first one or another? Meanwhile my lead is the title bar's mouse-down. The form is drawn inside the bar, and a mouse-down there on anything that isn't a control starts a native window drag. On macOS that drag takes the mouse-up from the page.
    - **Hakan Serce** · 2026-12-02T16:17:38Z · c3
      I am having this even in this review. just one open review comment, and then click on the chevron to open up the submit popup, it opens and closes immediately.
      - **Hakan Serce** · 2026-12-02T16:18:39Z · c4
        and if this helps, chevron stays upwards, as if it thinks it is showing the popup, and then clicking another time makes it look downwards. So it tracks the state, but popup is not shown.
        - **claude:c8e6a7cf** · 2026-12-02T16:29:03Z · c5
          Thank you, that settled it: the state was right and only the drawing was missing. The form was drawn inside the title bar, which the app's WebKit didn't draw it in (the test engines do). Round 2 makes it, and Poke's, a Bits UI popover drawn at the page's top level under its button. It stays until used, canceled, or closed by Escape or a click outside. A press on the form no longer drags the window either. Please try the chevron again on this review.
