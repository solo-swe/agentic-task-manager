+++
id = "01a239a2-47cb-73c4-b53c-79d080ec4305"
number = 259
title = "Release 0.47.0"
status = "approved"
tasks = ["ATM-880"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T02:01:06Z
updated = 2026-12-03T02:02:18Z
+++

Release 0.47.0, the sprint *Workspaces and Designs*, as AGENTS.md's *Versions* section describes.

## What changed
- **The version:** 0.47.0 in `Cargo.toml`; `Cargo.lock` follows.
- **`CHANGELOG.md`:** the `[0.47.0]` entry.
  - Added: a workspace's look and order, the app's commands and the server's routes, tabs per workspace, the sidebar's switcher, the Workspaces screen, menu and entry points, `atm task delete`, document zoom, the Help, and the designs.
  - Changed: no title bar switcher in the app, and a set-up project joins only its workspace.
  - Fixed: `task deps`, the review forms and replies, and project-focused switching.
  - Security: the Dependabot pins and `pin-project-lite`.
- **`WHATS-NEW.md`:** six plain bullets written from the changelog entry.
- **`docs/security-architecture.md`:**
  - The 0.47.0 entry: entry points, fields atm acts on, the app's state, dependencies, no CI change, and the written skill review for `docs/agent/commands.md`'s `workspace edit`/`move` and `task delete`.
  - Fixed ATM-840's entry, which still said a set-up project also joins `default` (CR-255 changed that).
- **`pin-project-lite` 0.2.17 → 0.2.19**, with your yes: 0.2.17 was yanked and `cargo deny` refused it. `Cargo.lock` only.
- **Screenshots:** regenerated in Docker. Four changed: the project chooser (now ending with *Configure Workspaces…*) and the Help (the new sections), each light and dark. I looked at both. No baseline's test was gone.

## Checks
- `pnpm run verify`: the check, the unit tests with coverage (2680), the build, the CLI suite and the screenshots (84) passed. The functional e2e passed 742.
  - Three `@timed` tests failed on that run with timeouts of 5 to 10 minutes each, the machine stalled under load.
  - Re-run alone, all 13 timed tests passed well within budget (a year's Timeline 58 ms, tab switches under 102 ms).
- `cargo test`: all passed.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo deny check`: advisories, bans, licenses and sources ok, after the `pin-project-lite` update.

## Push
Pushing, the release PR to `main`, merging, tagging and publishing are yours.
