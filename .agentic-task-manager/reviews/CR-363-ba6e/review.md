+++
id = "01a26ea4-b705-72a7-bf48-230225aeba6e"
number = 363
title = "CI installs cargo-nextest pre-built"
status = "approved"
tasks = ["ATM-1000"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T09:03:38Z
updated = 2026-12-13T09:08:10Z
+++

CI no longer compiles cargo-nextest; it installs the published binary instead.

- `ci.yml`: `taiki-e/install-action`, pinned to commit 062d8285 (v2.91.1), with `tool: cargo-nextest@0.9.152` and `fallback: none`. The action checks the download against the SHA-256 in its manifest at that commit; I checked the manifest has 0.9.152 for Linux, macOS (universal) and Windows. With `fallback: none`, a missing version fails the job rather than compiling.
- `ci-workflow.test.ts`: checks that the action is pinned by SHA, the version is pinned, there is no fallback, and nothing runs `cargo install cargo-nextest`.
- `security-architecture.md`: an entry for the new third-party action.

**Done when:** the install step takes under 30 s on every platform. I'll read the step timings from this push's CI run and add them as a reply here.

This is a CI workflow change (your call, review mode blocker). It's in this sprint because you pulled it in.
