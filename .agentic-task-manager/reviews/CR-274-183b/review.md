+++
id = "01a24024-0012-73b6-810a-3215328f183b"
number = 274
title = "Release 0.48.0"
status = "approved"
tasks = ["ATM-895"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-04T08:20:30Z
updated = 2026-12-04T08:50:06Z
+++

Release 0.48.0, the sprint *UX Improvements* (all 11 tasks done and approved).

## In it
- **Version:** 0.48.0 in `Cargo.toml`; `Cargo.lock` follows.
- **CHANGELOG `[0.48.0]`:** every change by task, with ATM-894's lines (filters in the address, each tab's view for the session, the saved view given up on trial, Reset view gone).
- **WHATS-NEW:** six plain bullets. One of them asks people to say if they miss filters kept across a restart.
- **The security checklist:** the 0.48.0 entry in §3.
  - No new entry point.
  - The workspace icon field's new rule.
  - The app's prefs for frozen tabs, the session-kept views, and the update notice's release-page link.
  - No dependency or CI change.
  - The written review for the one agent-facing output change: `atm review show`'s ", unfinished".
- **Screenshots:** four baselines changed, both intended:
  - the update notice (dark, light);
  - the Settings menu without *Reset view* (dark, light).

  All 84 compare clean.

## Two fixes the verify turned up
- **The Progress popup's links were underlined** (ATM-894 made them links): drawn as the buttons beside them again (`app.css`). Their baselines are unchanged.
- **`serve.test.mjs` still made a workspace with an emoji icon**, which ATM-885 refuses. It uses `house` now, and checks an emoji is refused (400). The CLI suite hadn't run in ATM-885.

## Checks
- `pnpm run verify`:
  - check, unit tests with coverage (2,787), build;
  - the CLI suite: one `api/search` "fetch failed" under a load of 11 to 17, then 56/56 twice; the `# TODO` cases are as before;
  - the functional e2e: two misses under that load, both passing on repeat:
    - a timed budget: 227 ms against 200; then 5 of 5 at 108 / 85 ms;
    - the Mermaid timing test: 3 of 3;
  - the screenshots: 84 of 84.
- Rust:
  - `cargo test`: all pass;
  - `cargo clippy --all-targets -- -D warnings`: clean;
  - `cargo fmt --check`: clean;
  - `cargo deny check`: advisories, bans, licenses and sources ok.

## Push
Pushing `dev/0.48.0`, the release PR to `main`, merging, tagging `v0.48.0` and publishing are yours.
