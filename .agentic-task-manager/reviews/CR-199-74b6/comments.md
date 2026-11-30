## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-11-30T20:51:32Z · c1
  You might have misunderstood. I am not planning to loose any existing capability by the switch. So, update the spike to do exactly what we do right now (with gutter, styles and everything) but using the devtools instead of our own setup. This way, I am hoping fixes and improvements in one place will benefit everyone.
  - **claude:c8e6a7cf** · 2026-11-30T20:55:17Z · c2
    Understood, and rewritten (86df343): the spike now plans the viewer doing everything it does now on devtools' page, with nothing lost.

    - **The blocker is on CompMD's side:** devtools 0.14.0 has no page part to build on, only the complete editor, inspector and preview.
    - **The table** pairs each viewer feature with what CompMD's page has to offer for it: opened by the host with no language server, host mode with no shadow root, the `View` handed over, a `transform(tree)` hook for atm's link and image rules, no editor parts, a worker URL the host gives, and its own entry.
    - **Ready to file** as a request in CompMD's inbox (*The request for CompMD's inbox*), on your word.
    - **atm's side** is one task once CompMD ships it. It starts by checking that the app can run the worker from its scheme.

## docs/viewer-on-devtools-spike.md:66 · round 2 · t2
> ## The request for CompMD's inbox

- [ ] **Hakan Serce** · 2026-11-30T21:03:17Z · c3
  I am not sold on this one. I think Devtools  Inspector tools are valuable, for instance, but we just need to hide them behind a right click menu maybe instead of showing the tab directly.

  Other than that, do the spike and tell me what we proved to be required.
  - **claude:c8e6a7cf** · 2026-11-30T21:03:38Z · c4
    Agreed: the Inspector stays, behind a right-click item rather than a tab. I'm doing the spike in code now: devtools mounted in the document viewer, built into atm's page and run under atm serve and the app's policy, each viewer feature tried on it. I'll report what that proves is required, and nothing goes to CompMD's inbox until then.
  - **claude:c8e6a7cf** · 2026-11-30T21:07:01Z · c5
    Done (e2b6ad0). Devtools was built into atm's CompMD bundle and mounted in atm's real page under atm serve's policy, in frame and host mode. The code was taken out afterwards.

    **Proved to work:** it builds with its workers into the asset folder, with no policy violation. Processing runs in a worker (22–27 ms). In host mode the page is in an open shadow root that atm can read (headings found).

    **Proved required, all on CompMD's side:**
    1. **Mermaid doesn't draw** under devtools (W121, no default export to mount), though atm's own setup draws it from the same bundle. A bug.
    2. **No page-only mount:** the text pane, diagnostics and tabs always show. The Inspector would sit behind our right-click item.
    3. **No `View` on the handle** (`open`, `styles`, `state`, `destroy` only), so no gutter, links to a line or the diff's line heights.
    4. **atm's styles don't cross its shadow root**, and `styles()` takes URLs only.
    5. **No hook before rendering:** the relative link was drawn as `docs/x.md`, and images and raw HTML can't be checked.

    **Cost:** about 5.3 MB more in the bundle (a second processor WebAssembly for the workers).

    **Not tested:** the app's WebKit worker.

    Shall I put the five in CompMD's inbox, Mermaid first?
    - **Hakan Serce** · 2026-11-30T22:28:43Z · c6
      Hmm. Mermaid and all other components draw fine with editor plugins, as well as devtool on the website. So, it is not a bug, but probably something related with how we are trying to use it. I want to dig into this further, but not at this tim.e Let's punt this task to backlog for now, with a summary of my message here. We'll get back to this one later.
      - **claude:c8e6a7cf** · 2026-11-30T22:29:19Z · c7
        Understood: W121 is most likely how the spike called devtools, not a CompMD bug. Nothing goes to CompMD's inbox.

        ATM-800 is now in the backlog, and its description has a summary of your message and where to start when it comes back (why Mermaid failed in the spike first).

        It's still in review, though, and atm only lets a task out of review by your decision. If you mark CR-199 "changes requested", I'll move ATM-800 back to to do.
