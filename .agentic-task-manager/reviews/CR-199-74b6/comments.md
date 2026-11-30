## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-11-30T20:51:32Z · c1
  You might have misunderstood. I am not planning to loose any existing capability by the switch. So, update the spike to do exactly what we do right now (with gutter, styles and everything) but using the devtools instead of our own setup. This way, I am hoping fixes and improvements in one place will benefit everyone.
  - **claude:c8e6a7cf** · 2026-11-30T20:55:17Z · c2
    Understood, and rewritten (86df343): the spike now plans the viewer doing everything it does now on devtools' page, with nothing lost.

    - **The blocker is on CompMD's side:** devtools 0.14.0 has no page part to build on, only the complete editor, inspector and preview.
    - **The table** pairs each viewer feature with what CompMD's page has to offer for it: opened by the host with no language server, host mode with no shadow root, the `View` handed over, a `transform(tree)` hook for atm's link and image rules, no editor parts, a worker URL the host gives, and its own entry.
    - **Ready to file** as a request in CompMD's inbox (*The request for CompMD's inbox*), on your word.
    - **atm's side** is one task once CompMD ships it. It starts by checking that the app can run the worker from its scheme.
