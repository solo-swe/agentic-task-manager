## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-18T22:24:22Z · c1
  How does this work for remote projects? Is it stored on the client or host? Should be client
  - **claude:04883633** · 2026-12-18T22:27:26Z · c2
    On the client. The remembered tabs are in the dashboard's preferences (`prefs.ts`, under `projectTabs`), in the browser's or the app's own `localStorage`, on the machine where you use the dashboard. Nothing is sent to atm, and nothing is stored on a remote machine.

    A remote project is remembered by its page ID, `<id>@<machine>`, so it is kept apart from a local project with the same ID, and from a copy of it on another machine. In round 2 I added a test for exactly that, and the module's header now says where the tabs are kept.

    One consequence: on another computer, or in another browser, each project opens on its first tab until you choose one there. That seems right for a per-person view choice. If you'd rather it followed you across machines, it would have to be stored in atm, which is a different design.
