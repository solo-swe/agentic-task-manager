+++
id = "01a28b0f-2c4d-754b-a079-463ee45aaba3"
number = 455
title = "Each project shows its own tab, a new one its first, titled as shown"
status = "approved"
tasks = ["ATM-1122"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T21:29:17Z
updated = 2026-12-19T02:58:25Z
+++

A bug fix: clicking projects in the sidebar one at a time left them on different tabs depending on the order.

**Cause.** `tabOf(address, current)` in `state.svelte.ts` fell back to the tab shown at that moment when the address named no tab (a project's row the first time, a project kept and shown again). So the next project took the previous project's tab. `?sprint=active` showing up on some and not others followed from it: the parameter is written only on the sprint views.

**Fix.**
- `tabOf(address)`: the tab the address names, else the first tab the user's view shows (`firstProjectTab`, new in `customization.ts`). Never the tab shown before.
- The tab's title (`places.ts` `tabTitle`, used by the sidebar's rows and the title bar) took an address with no tab to be the project's *Overview*, while the page showed its Kanban. It now gets the same first tab and names its item (*Tasks*). The screenshots for the report caught this. The title bar's e2e test now expects *Tasks*.

**Check.**
- Unit tests: `state.test.ts`, each project its own tab whatever the order (3 failed on the old code). Also `places.test.ts` and `customization.test.ts`.
- e2e: a new `app.spec.ts` test walks four projects top to bottom and back.
- The test report with screenshots is in `docs/test-reports/ATM-1122/`.
- The whole functional e2e suite passes. `app.spec` passes in WebKit too.
