+++
id = "01a24e69-70d9-750e-8b2a-1cd85a7f1e21"
number = 281
title = "CompMD 0.17.0: controls on code blocks and images, CEL extensions"
status = "approved"
tasks = ["ATM-917"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-07T02:51:02Z
updated = 2026-12-07T06:00:39Z
+++

CompMD 0.16.0 → 0.17.0: the five `@compmd/*` packages, the `tauri-plugin-compmd` and `compmd-host` crates, and the Mermaid and wireframe packs at 0.4.1 (card and columns are already at their newest, 0.3.0). 0.16.1 was skipped: only 0.17.0 is the newest.

## What to check
- **Controls on boxes** (new in 0.17.0, on by default): every rendered code block, so every Mermaid diagram and wireframe, and every image box, now shows CompMD's toolbar on hover or focus: *Zoom in*, *Zoom out*, *Fit*, a hand tool to pan, and *Expand* (the box over the whole window). `app.css` gives it atm's colors (`--compmd-control-background`, `-color` and `-border` from `--surface`, `--text` and `--border`). Open a document with a diagram and look at it in both themes.
- **ATM-865** (open a diagram in a zoomed view with zoom and pan, blocked on you) is mostly covered by these controls, built into CompMD. Whether it is done, or what is left of it, is your call.
- **ATM-898** still waits: `@compmd/render` 0.17.0 has the per-view `resolve(destination, kind)` for relative images, links and fonts, but the sandbox's `open()` doesn't pass one through yet.
- **`atm docs compmd`** (`docs/agent/compmd-llms.txt`) is CompMD's `spec/llms.txt` at `v0.17.0`, plus atm's header line. CEL's extensions replace `md.sort`, `md.sortBy`, `md.reverse`, `md.slice`, `md.unique`, `md.min` and `md.max`, which are removed (F024). It adds a document's own functions, `md.encodeUriComponent` and a box's `controls`. No atm document or task text used the removed functions.
- **Security doc:** a 0.17.0 entry. The frames' policy allows `'wasm-unsafe-eval'` again (for WebAssembly packs), still inside the opaque-origin frame. `compmd-host` only renames types. The agent guide's change is reviewed in writing (§3.3).
- The other breaking changes are TypeScript type renames (`Observed`, `Processed`, `Resolved`, …). atm imports none of them.

## Checks
`pnpm run check`, 2786 unit tests, `pnpm run size` (the page is 1118 KB before inlining), `cargo clippy --all-targets -D warnings`, `cargo test`, `cargo deny check` and `cargo fmt --check` all pass. The functional e2e suite: 782 passed, 0 failed. Not run: the screenshots. The ones showing code blocks or diagrams may change (the toolbar shows only on hover), and the release task regenerates them.
