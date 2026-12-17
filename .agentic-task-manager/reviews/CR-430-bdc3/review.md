+++
id = "01a27d83-491a-7591-8b6c-48ede828bdc3"
number = 430
title = "CompMD 1.2.0 and its packs 1.0.0, embeds still asking first"
status = "approved"
tasks = ["ATM-1095"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T06:21:25Z
updated = 2026-12-16T07:36:50Z
+++

CompMD 1.0.0 → 1.2.0 (the npm packages and the Rust crates `compmd-host` and `tauri-plugin-compmd`), and the four bundled packs (Mermaid, wireframe, card, columns) 0.3 and 0.4 → 1.0.0.

## What the releases change
The notes are in each package's README, since the GitHub releases only describe the language server.
- **Processor 1.1/1.2:** spec version 1.1; better diagnostics and completion. Nothing for us to adapt.
- **Sandbox 1.2:** `Gone` renamed `GoneReason`, the old name kept. We don't use it.
- **Packs 1.0:** they name the spec version they're written for. No syntax changes.
- **Vite plugin 1.2:** CompMD's YouTube, Vimeo, Spotify, SoundCloud, Bluesky, X and Instagram embeds now **open their players as the page draws**, unless the configuration says `"embeds": "confirm"`. When they open, each provider learns of every reader.

## Please check: `"embeds": "confirm"`
I set `"embeds": "confirm"` in `dashboard/compmd.config.json`, so the embeds behave as before: strict, asking the reader before a player opens. That's what you chose for ATM-1017. A new integration test holds it. With the default, the plugin would give the seven embed packs trust of their own in the policy.

## Also changed
- `compmd.config.json` pins the packs' new versions. The runtime folder is now `dist/assets/compmd/1.2.0/`, derived as before.
- In the agents' docs, the `llms.txt` copy is marked 1.2.0 (unchanged since 1.0.0) and `docs/agent/packs.md` names the packs' versions.
- The 0.51.0 changelog entry doesn't exist yet. The release task can say: "CompMD 1.2.0, its packs 1.0.0; embeds still ask before opening."

## Tests
- `pnpm run check`: clean, 955 checks.
- Unit tests with coverage: 2103.
- Integration tests: 816, with the new embeds test.
- Rust tests of atm-api, atm-app and atm-common: 984. Clippy is clean.
- `serve.test.mjs` and `dev-api.test.mjs`: 58.
- Functional e2e: 758 passed. The 67 screenshot tests fail locally outside Docker, as before.
- Test report, the four packs in Chromium and WebKit, dark and light: `docs/test-reports/ATM-1095/report.md`.
