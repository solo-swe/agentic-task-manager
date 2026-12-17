+++
id = "01a28235-32df-7622-862b-134e3ef7d40b"
number = 439
title = "Release 0.51.0"
status = "approved"
tasks = ["ATM-1103"]
author = "claude:04883633"
reviewers = []
created = 2026-12-17T04:14:14Z
updated = 2026-12-17T04:24:41Z
+++

Release 0.51.0, the sprint _Fast Releases_.

## What to check
- **`CHANGELOG.md`** and **`WHATS-NEW.md`**: the 0.51.0 entries. What's new has six bullets, in plain words.
- **`docs/help.md`**:
  - Settings ▸ Sidebar and General ▸ Notifications (ATM-1091, ATM-1094).
  - Remote projects under a header per machine (ATM-1092).
  - Agents asking for review by default (ATM-1097).
- **`docs/security-architecture.md`**: the §3.3 entry for 0.51.0.
  - It covers the guards removed (ATM-1098 to ATM-1102), the accepted risks, `unsafe` in the app (ATM-1100), the dependencies and CI.
  - The written skill review is for the changes to the skills and `docs/agent/` (ATM-1062, ATM-1095, ATM-1097, ATM-1102).
  - I27 also gains `move_remote_project` (ATM-1092), which the sprint added without listing it.
- **`guardrails.spec.ts`**: the page's size limit goes from 1.5 MiB to 1.75 MiB, for `yaml` (ATM-1102). Your decision, recorded in the test's comment. CMD-IN-26 asks CompMD for a lossless frontmatter parse, which would let atm drop `yaml`.
- **The version**: 0.51.0 (`Cargo.toml`, `Cargo.lock`).
- **The screenshots**: four baselines regenerated in Docker.
  - About and Help: the Remoting line (ATM-1096).
  - The narrow projects overview: the one-line footer (ATM-1093).

## Checks run locally
- clippy, `cargo fmt --check` and `cargo deny check` pass.
- The Rust tests: 3,044 passed.
- The CLI suite: 1,037 passed, 0 failed.
- `pnpm run check`: 955 passed.
- The unit and integration tests: 2,952 passed.
- The e2e functional suite passes, and the screenshots pass in Docker.

## Before the release PR merges
- **The agent sandbox is due** (§3.1): the skills and `docs/agent/` changed. It needs the model API key, so you run it or decide to merge without it.
- **ATM-1100 on a Mac**: CI's Clippy (macOS) passes, so the guard compiles and lints. Building the app and trying it by hand are still with you.
- **Opening, merging and tagging the release** are yours.
