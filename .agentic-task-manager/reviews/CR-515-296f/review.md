+++
id = "01a2935d-67d3-7764-8a89-439dfd1b296f"
number = 515
title = "Release 0.52.0"
status = "approved"
tasks = ["ATM-1160"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T12:11:41Z
updated = 2026-12-20T18:37:57Z
+++

Release 0.52.0, the sprint Code Reviews That Work.

**What's in it**
- Version 0.52.0 (`Cargo.toml`, `Cargo.lock`).
- `CHANGELOG.md` and `WHATS-NEW.md` 0.52.0 entries (six plain bullets), ATM-1161 and the audits included.
- `docs/help.md`: the Code reviews topic.
- `docs/security-architecture.md`: the 0.52.0 entry, with the written review in place of the agent sandbox (your decision, 2026-12-20), ATM-1161's takeover included.
- 10 regenerated Linux screenshot baselines.
- Three test files formatted by hand (prettier's own output, applied with Edit), which had been failing CI's lint.
- Two timed e2e tests fixed: they looked for Reply and Resolve in the diff, where ATM-1137 left only the thread's mark. They hadn't run since, as the timed project runs only once everything else passes.

**Checks**
- CI green on 2cac4f1a (run 50621596975): every job, the screenshots too.
- Locally: cargo nextest, clippy, fmt, cargo deny, the CLI suite, `pnpm run check`.
- Not run locally: the full e2e (part of `dashboard/.svelte-kit` is owned by root). CI ran it.

**Known flaky, not fixed here**
- `documents.spec.ts:180` in WebKit (a sheet's edge measured past the window once).
- `review-page.spec.ts:44` (the test checks for the updates icon before the poll's answer has drawn it).
Both are to root-cause once the local e2e runs.

The release PR, merging and the tag follow once this is approved.
