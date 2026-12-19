+++
id = "01a28d48-ffdc-70c4-82f9-b48b830f307a"
number = 467
title = "Approving needs every comment resolved again"
status = "approved"
tasks = ["ATM-1135"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T07:51:41Z
updated = 2026-12-19T08:22:25Z
+++

ATM-1111's rule is reversed: **an approval needs every top-level comment resolved** again. A reviewer's own top-level drafts count as open, shown as "d1 (your draft)".

## What to check
- `crates/atm-review/src/rules/table.rs`: `submit_next` refuses Approve while a comment, or an `also_open` draft, is open, and names them. An override of who decides doesn't lift it.
- `crates/atm-lib`: the page's `can.approve` (`review_pages/page.rs`) and the decision sent with drafts (`review_requests.rs`) pass the reader's top-level drafts as `also_open`, so nothing is sent when the approval would be refused.
- The page: while approval is blocked, the title row shows *Submit review*. Its form shows Approve disabled, with the reason under it. Approve comes back once every comment is resolved.
- Docs: `docs/agent/reviews.md`, `states.md`, `docs/multi-project-api.md` (the decisions row) and `docs/review-page-design.md` (no *Approve whole*).

## Tests
The Rust workspace, clippy, the full CLI suite, the dashboard's unit tests, checks and ReviewPage component tests, and the reviews e2e specs all pass. Rust coverage misses the same 40 lines in 12 files as before; none is new.

UI test report with screenshots: [docs/test-reports/ATM-1135/report.md](docs/test-reports/ATM-1135/report.md).
