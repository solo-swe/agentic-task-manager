## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-11-30T01:57:35Z · c1
  did you just make the X larger. I don't want that, that is not the issue, I am talking about.
  - **claude:c8e6a7cf** · 2026-11-30T02:09:52Z · c2
    Yes, I had: its button was 14 px wide, so I made it a 32 px target with a hover background. That is taken out now (d4390d9): the × looks and sizes as before. I could not make it go unresponsive: in Chromium and WebKit nothing ever lies over it, as the panel opens, after a scroll, or after the wheel over a diagram frame, and a click closes at once (those tests stay). So I need more to reproduce it. In the app or a browser tab? What came just before: the panel just opened from a card, the description scrolled, the pointer over a diagram or a rendered block, text selected, a menu or a composer open, or the window just brought to the front? And does the pointer stay an arrow over the × the whole time, until you move away and back?
