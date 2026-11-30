## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-11-30T01:57:35Z · c1
  did you just make the X larger. I don't want that, that is not the issue, I am talking about.
  - **claude:c8e6a7cf** · 2026-11-30T02:09:52Z · c2
    Yes, I had: its button was 14 px wide, so I made it a 32 px target with a hover background. That is taken out now (d4390d9): the × looks and sizes as before. I could not make it go unresponsive: in Chromium and WebKit nothing ever lies over it, as the panel opens, after a scroll, or after the wheel over a diagram frame, and a click closes at once (those tests stay). So I need more to reproduce it. In the app or a browser tab? What came just before: the panel just opened from a card, the description scrolled, the pointer over a diagram or a rendered block, text selected, a menu or a composer open, or the window just brought to the front? And does the pointer stay an arrow over the × the whole time, until you move away and back?
    - **Hakan Serce** · 2026-11-30T16:19:21Z · c3
      This might be happening under load or something. It takes a few seconds to come back to normal responsive state. Take back the change you made first, I don't want a large X. Then try opening a large review from the task details with a lot of large comments and closing it , maybe then you can see.
      - **claude:c8e6a7cf** · 2026-11-30T17:32:46Z · c4
        The larger × was already taken out in round 2 (d4390d9). Round 3 has the real cause, found as you suggested.

        **Reproduced:** a task's details, its review with 180 long comments (each with a TypeScript block), Back, the ×. On a CPU slowed 10× (Chromium's throttling, standing for a loaded machine) the page was blocked for about 1.7 s after Back before the × answered, and opening the review froze it for about 9 s. At normal speed the same steps took about 0.2 s and 0.8 s, which is why I couldn't see it before.

        **Why:** every comment was drawn by CompMD at once when the review opened (a long freeze), and left work behind when it was gone: tearing down all those drawn comments, and CompMD still highlighting their code.

        **Changed (f6796c7):** a review's comments are drawn in turns, nearest the view first, when the page is idle, as its diffs already are; until its turn a comment shows its text as written. Leaving the review cancels the turns not taken.

        **Measured:**
        - Opening from the details: 776 → 223 ms at normal speed, about 9.4 → 1.7 s slowed 10×.
        - At Back, 2 or 3 comments are drawn instead of 181, so there is much less to tear down.
        - A new timed test holds both inside the page: 90 ms to open, 43 ms back, budget 200 ms.

        **Still CompMD's:** the code block CompMD is highlighting when its view is destroyed is still highlighted, with its language's grammar loaded first. Slowed 10×, that alone keeps the page busy for most of a second after Back. It's in CompMD's inbox as IN-8.

        Tests: a functional test in Chromium and WebKit (comments as written until drawn, drawn in turn, nothing of the review left after Back, the × closes), the timed test, the full e2e and the unit tests.
