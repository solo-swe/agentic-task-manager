+++
id = "01a275dc-60f4-721d-a130-2c1eb908147b"
number = 405
title = "The offline banner counts down to the next retry"
status = "approved"
tasks = ["ATM-1055"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:41:46Z
updated = 2026-12-14T19:13:37Z
+++

While a machine is away, the banner counts down to the next retry (*retrying in 7 s*, *6 s*, …) and says *retrying…* once one is due, instead of keeping the words it was told (ATM-1049's F5: *retrying in 0 s*).

**What to check**
- atm-lib `remote.rs`: `Reconnecting { retry_in: 0 }` reads *{machine} offline · retrying…*.
- Dashboard: `linkWords` in `machine-link.ts` counts `retry_in` down from when the state was told (`toldAt`, set in `links.svelte.ts`); `RemoteStatus.svelte` ticks once a second only while reconnecting.
- Tests: the table in `machine-link.test.ts`, fake timers in `machine-links.test.ts`, the component test, and the e2e *machine away* test on Playwright's clock (*retrying in 7 s* after 3 s, *retrying…* after 10).

**Test report:** [docs/test-reports/ATM-1055/report.md](docs/test-reports/ATM-1055/report.md), from ATM-1049's run in the real app against Docker machines: the banner read every 1.5 s while gone was stopped. Round 2 adds the report.
