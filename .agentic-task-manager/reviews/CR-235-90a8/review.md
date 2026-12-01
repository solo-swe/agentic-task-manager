+++
id = "01a23360-2d90-7032-b400-a21b360090a8"
number = 235
title = "Release 0.46.0"
status = "approved"
tasks = ["ATM-825"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T20:51:10Z
updated = 2026-12-01T21:30:21Z
+++

Release 0.46.0, the sprint *Tab Focused Layout*, ready to ship.

## What to review
The range also holds ATM-834's and ATM-835's commits; both were reviewed and approved (CR-233, CR-234). Three parts are new here:
1. **The release:**
   - The version is 0.46.0.
   - `CHANGELOG.md` and `WHATS-NEW.md` have their 0.46.0 entries. What's New has 6 bullets, the last on the Apache License 2.0.
   - The security doc's 0.46.0 entry, with the written skill review for `/atm-triage-inbox` and `docs/agent/` (no API key for the sandbox run).
2. **The screenshots:**
   - The Linux baselines are regenerated for the sprint's changes: the Timeline tab, the Overview strip, Tasks' sub-tabs in the content, the Apache footer.
   - The update notice's screenshot now runs at a fixed clock. The Overview's strip is drawn from now, so its picture drifted with the time of day; the other screenshots of that fixture already fixed the clock.
3. **ATM-833's follow-up** (`cd818548`, made after CR-232's approval, which an approved review can't take as a round):
   - A sheet's or menu's scroll lock leaves the title bar in place.
   - The sidebar's toggle comes before Back and Forward.

## Checks
- `pnpm run verify`:
  - Passed: check, unit tests with coverage, the build and the CLI suite.
  - The functional e2e: one `@timed` budget missed, a tab switch in the app at 331 ms against 200, while the machine ran at a load average of about 20 from other work. Measured again, five repeats all stayed under the budget (List 104–163 ms, Dependencies 152–197 ms); on a quiet machine earlier today it was 102 ms. The full e2e passed on the rerun (701).
  - The screenshots: 84 passed when regenerated on this code.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo deny check` passed.
- CI on `dev/0.46.0`: Rust passed on Linux, macOS and Windows. The only failures were the update notice's screenshot, fixed in this range, and two runs where GitHub assigned no macOS runner.

## After approval
Pushing, the release PR to `main`, merging, tagging and publishing are yours. ATM-823's fifth Windows run is in progress.
