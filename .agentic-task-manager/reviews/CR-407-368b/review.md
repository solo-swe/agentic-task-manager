+++
id = "01a2760a-430e-74ff-89d3-ff7523d2368b"
number = 407
title = "CI and release times measured against the 10-minute targets"
status = "approved"
tasks = ["ATM-999"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T19:31:53Z
updated = 2026-12-14T19:38:44Z
+++

CI and release times measured against the 10-minute targets.

What to check:
- `tests/ci/timings.mjs` reads a run from GitHub's REST API through `gh` (the jobs' steps with their start and end) and prints a Markdown table: the run's wall time, each job's total against the target, and its longest steps. `node tests/ci/timings.mjs <run id>... [--top N]`.
- Its unit tests, `tests/scripts/ci-timings.test.mjs` (29, in the CLI suite's folder so `run.mjs` runs them), read a real green CI run downloaded from GitHub into `tests/ci/samples/`: the jobs answer as GitHub sent it, and the run without its commit, actor and repository (no emails or accounts in it).
- `docs/ci-timings.md`: the baseline for the last three green runs on remote-projects, the 0.49.0 merge's run on main, and the 0.48.0 and 0.49.0 releases, with what each points to.

Findings:
- Warm on the branch, only Windows is over (11 to 14 min): its CLI suite and its tests. macOS went over once by 4 s, Playwright once (12m 34s).
- Cold on main, every Rust job is 20 to 35 min: compiling for the tests and again for clippy.
- The release's wall time is the app job (26 to 33 min), which compiles atm again from nothing: the other jobs are under 6 min.
