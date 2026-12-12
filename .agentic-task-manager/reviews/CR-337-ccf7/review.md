+++
id = "01a26779-d66d-73cf-b2cf-6ef5e267ccf7"
number = 337
title = "CompMD 0.20.0: packages and crates from 0.17.0"
status = "approved"
tasks = ["ATM-965"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T23:39:27Z
updated = 2026-12-11T23:41:40Z
+++

CompMD 0.17.0 to 0.20.0 (ATM-965), the way ATM-917 took 0.17.0.

What to check:

- **Versions:** the five @compmd packages at 0.20.0 (with @compmd/host), and the compmd-host and tauri-plugin-compmd crates at =0.20.0 (with compmd-pack). The packs stay at Mermaid and wireframe 0.4.1, card and columns 0.3.0, still their newest. No dependency added or removed.
- **What changed, from the packages’ READMEs and the crates’ code** (no changelogs ship):
  - The crates: tests, and one lookup made safe on a registry answer without versions. Nothing atm calls changed.
  - 0.18.0: drawings start fitted to their box (zoom=natural for their own size); file params for packs; the sandbox’s open() takes a resolver per view (resolve, files), which **ATM-898 waits for**: it can now go ahead as its own task.
  - 0.19.0: a pack may show a provider’s page (an embed) in a frame the host page makes. atm’s frame-src allows CompMD’s frame origin only, so such an embed never loads and shows its fallback; no bundled pack asks for one.
  - 0.20.0: a frame’s asks travel as keyed window messages; the frames speak protocol 8. The page and the frame documents come from one build, so they match.
- **atm docs compmd:** CompMD’s spec/llms.txt at v0.20.0 is the same as at v0.17.0; only the copy’s header moved. It is a docs/agent change, so the agent sandbox run before the release PR covers it.
- **docs/security-architecture.md:** a CompMD 0.20.0 section beside 0.17.0’s. **CHANGELOG:** an entry under Changed.

Tests: the unit, integration and check suites (3162), svelte-check, pnpm run check, the build and pnpm run size; the whole functional e2e suite in Chromium and WebKit (780 passed; only the screenshots fail locally, as always); cargo nextest for atm-api, atm-common and the app (901), clippy, cargo deny, and the CLI’s serve suite (56). Screenshots with diagrams may change from boxes starting fitted; they are regenerated in the release task.
