+++
id = "01a22d37-354a-77f4-9870-eec52dd2918f"
number = 196
title = "ATM-802: CompMD 0.14.0"
status = "approved"
tasks = ["ATM-802"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T16:08:42Z
updated = 2026-11-30T16:16:59Z
+++

CompMD 0.12.0 → 0.14.0 (skipping 0.13.0), from the published packages and crates.

**The pins:** the four `@compmd/*` packages at 0.14.0 (`@compmd/host` and `@compmd/registry` follow), `tauri-plugin-compmd` and `compmd-host` at `=0.14.0` (`compmd-pack` follows). No dependency added or removed in either lockfile. `minimumReleaseAgeExclude` names 0.14.0, released yesterday by CompMD's author.

**What changed in CompMD** (the tags compared): mostly its editor support (the language server, Neovim, Emacs, Helix), which atm doesn't ship. What reaches atm:
- the sandbox's highlighting tokenizes each line whole (Shiki's time limit off), so a long line is never left half coloured on a busy machine;
- a component's `doc` and `examples` in its signature, and definitions' examples in the expanded tree, only when a host asks; atm doesn't.
- `compmd-host`'s and the Tauri plugin's code is unchanged between the tags (manifests and READMEs only), so the serving contract, the registry client and I26 are as in 0.12.0. The security doc has an entry saying so.
- `spec/llms.txt` is unchanged; `docs/agent/compmd-llms.txt`'s header now names v0.14.0 (commit `e492be791bbc`).

**Performance** (`docs/review-performance.md`, new section): 0.14.0 then 0.12.0 on this Mac, three runs each of the timed tests and the real review. No change outside the runs' spread. The WebAssembly is 1.1% larger (3,834,657 → 3,877,215 bytes); `compmd.js`, the frames' runtime and the page are the same size.

**Checked:** `pnpm run check`, the 2165 unit tests, the build, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo deny check`, and the full e2e (659 passed: functional, WebKit, timed and the real review).
