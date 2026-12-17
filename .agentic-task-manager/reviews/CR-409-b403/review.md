+++
id = "01a27746-61ff-7279-a41a-5d2ab587b403"
number = 409
title = "CI compiles the workspace once per platform"
status = "approved"
tasks = ["ATM-1001"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T01:17:11Z
updated = 2026-12-15T01:23:54Z
+++

CI's one Rust job per platform (fmt, clippy, nextest compiling and running, `cargo build`, the suite, one after the other: 14 min on Windows, 23 before ATM-1000) becomes four, so the workspace's tests compile once per platform and the rest runs beside each other.

## The jobs, per platform (Linux, macOS, Windows)
- **Rust build**: the dashboard, then `cargo nextest archive` (the test binaries and what they need) and `cargo build -p atm-cli` (the suite's atm, on the dependencies the archive compiled). Uploads one artifact: the archive, the binary and `dashboard/dist/` (an app test reads its CompMD folder from disk). Cached as before, saved from main only.
- **Clippy**: fmt and clippy, from the start, beside the build (its own check build), not before it.
- **Rust tests** (needs the build): `cargo-nextest nextest run --archive-file … --no-fail-fast`, no compile and no toolchain. The checkout is at the build's path (the same on a platform's runners), so the tests' `env!` paths and fixtures hold without remapping.
- **CLI suite** (needs the build): `pnpm install` for the dev server's test, the downloaded atm, the suite, and the benchmark on Linux.

## Things to check
- **The ruleset** (`.github/rulesets/main.json`): `Rust (X)` gives way to `Rust build (X)`, `Clippy (X)`, `Rust tests (X)`, `CLI suite (X)`, all twelve required. The build is required too: a job skipped because the job it needs failed counts as passing. **You apply it on GitHub**; until then main still requires `Rust (X)`, which no longer exists, so the release PR can't merge until it's applied.
- A matrix job's `needs` waits for all three builds, so Linux's tests start once Windows' build is done. The wall time is Windows' either way; split per platform if you'd rather Linux reported sooner.
- `ci-workflow.test.ts`: a check that only the build and clippy jobs compile, that the tests and the suite need the build's artifact, and that every Rust job is required.
- `AGENTS.md`'s CI section says how the jobs are split.

## Tested
- Locally: `cargo nextest archive` then `cargo-nextest nextest run --archive-file` from it: 3025 passed, 1 skipped (as before). The checks project: 935 passed.
- The push of this commit runs the new layout on GitHub's runners: its result will be on the review.
