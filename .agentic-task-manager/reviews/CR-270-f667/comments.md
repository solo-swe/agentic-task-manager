## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-04T03:53:12Z · c1
  Cmd-click acting as plain click makes sense, consistent with jumping to the projects existing tab instead of creating one when there exist one already.

  There might be other things to check here, which might challenge the model. individual CRs still open on their own tabs, maybe individual documents as well? Let's double check that.

  Close other tabs can close pinned tabs as well. There is no pinned tabs in that layout, so makes sense from a user experience point of view.
  - **claude:c8e6a7cf** · 2026-12-04T04:24:56Z · c2
    Checked: in project-focused nothing opens a review or a document in a tab of its own when its project has one. Every way of opening a tab in the app goes through one function (`tabActions.open`), which applies the rule:

    - a review link ⌘-clicked (a card's, the Code Reviews list's, the task details'), *Open in New Tab* on it;
    - a document on the Documents page ⌘-clicked, a document link in the details;
    - a task of another project (its tab, if it has one);
    - a deep link from outside (`atm://…`, a notification): the project's tab, shown, at that page.

    So a review opens in the project's tab (the review's page, Back returns), and a document in the viewer over the page, as a plain click does. The only exceptions are on purpose: *Open in New Window* and *Move to New Window* make a window of their own.

    Added to the e2e (in f512e97, with CR-269's round, as both touch app.spec.ts): a deep link to CR-2 while another tab is shown goes to the project's tab; a document ⌘-clicked opens the viewer in the same tab; still two tabs.

    And noted: ⌘-click as a plain click, and Close Other Tabs closing pinned tabs, as you said.
    - **Hakan Serce** · 2026-12-04T06:49:31Z · c3
      ok
