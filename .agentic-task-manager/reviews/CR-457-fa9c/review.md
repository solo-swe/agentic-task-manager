+++
id = "01a28b2a-717e-75e9-8f0e-19d8cb47fa9c"
number = 457
title = "One Playwright run per checkout: never reuse another run’s server"
status = "approved"
tasks = ["ATM-1124"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T21:59:04Z
updated = 2026-12-19T02:55:21Z
+++

**What I found.** Neither failure the task lists reproduces at HEAD:
- the full functional suite ×3 at 4 workers: 2,340 tests passed;
- the live-review test (reviews.spec, *redraws nothing*): 330 runs passed, 150 of them under load. Its first draw takes ~350 ms against `drawn()`'s 5 s, so a slow machine alone can't make it fail;
- `review-page.spec` ×10 at 4 workers: 340 passed.

**What I did hit, and fixed.** Running two Playwright runs at once in one checkout (to load the machine), the second failed 182 of 340 tests on `ERR_CONNECTION_REFUSED`. `playwright.config.ts` gives a checkout one port (`4173 + hash`), and locally reused a server already on it (`reuseExistingServer: !CI`, the harness's boilerplate since T-006). The second run reused the first's server. When the first ended, Playwright stopped that server under the second, and every later navigation was refused.

The task's earlier failures happened in this session while I often had a background run going in the same checkout. This is the one deterministic way I found to get them, though their recorded errors were assertions, not refused connections, so I can't prove it was their cause.

**Fix.** `reuseExistingServer: false`, as CI already runs. A second run in a checkout now stops at its start ("http://localhost:4930/ is already used"), checked with a run going. The first run is unaffected, and a worktree keeps a port of its own. AGENTS.md says to run one Playwright run at a time per checkout.

**Not done:** a cause written down for the live-review test's one failure. There's no failure left to look at. If it comes back, `--trace on` for that run is how to catch it; the config keeps traces for CI's retries only. I'd leave the task done with this, unless you want it kept open until a recurrence.
