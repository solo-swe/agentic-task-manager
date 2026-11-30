+++
id = "01a22979-4cb7-7312-972b-fa7a3c2719bc"
number = 187
title = "ATM-791: CompMD 0.12.0, and the wireframe, card and columns packs"
status = "approved"
tasks = ["ATM-791"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-29T22:42:25Z
updated = 2026-11-30T01:57:47Z
+++

Two commits.

**1. CompMD 0.12.0** (2eec7ca), the bump the task allows first, in its own commit. The packages and crates are at 0.12.0. Measured before and after, as ATM-780 did; see `docs/review-performance.md` "CompMD 0.12.0": no change outside noise. The WebAssembly is 25% larger, which costs only its load. Worth a look:
- `tauri-plugin-compmd` 0.12 always enables `compmd-host`'s registry client (`ureq`, `rustls`, `webpki-roots`). It is unused: atm's bundle names no registry, so no request is made. `deny.toml` now allows CDLA-Permissive-2.0 (`webpki-roots`), as you approved. The security doc's "CompMD 0.12.0" entry has the detail.
- The serving contract now percent-decodes path segments, so an encoded `..` is refused.

**2. The packs** (1d12cfb): wireframe 0.1.1, card 0.1.0 and columns 0.1.0, pinned, ambient and strict in `compmd.config.json`.
- Only the wireframe pack has code. Its built module draws in a strict frame, as Mermaid does.
- Card and columns are no-code CompMD definitions. They expand to boxes in the page, so the sandbox gets nothing for them. That's why the e2e checks a frame for the wireframe only, rather than "each in a strict frame" as the task worded it.
- A new `atm docs packs` topic (`docs/agent/packs.md`) tells agents how to write each. `atm-create-tasks` and `docs/agent/tasks.md` point to it. A skill changed, so the security doc has a written review instead of a sandbox run.
- Tests:
  - unit: the request lists the four packs; a wireframe is a strict built module; card and columns give the sandbox nothing.
  - e2e: Chromium and WebKit.
  - CLI: the `atm docs` scenario lists `packs`.
  - One older unit test imported a `card` from an unlisted pack. It now uses a name nothing defines.

Checked: `pnpm run check`, 2139 unit tests, the functional e2e suite (636 passed), the CLI suite, and cargo test, clippy and deny on the bump.
