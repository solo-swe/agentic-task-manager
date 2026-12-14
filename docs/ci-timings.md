# CI and release timings

Where CI and the release spend their time, measured against the release-speed targets (ATM-999): **every CI job under
10 minutes**, and **a pushed tag to a drafted release under 10 minutes**. The tasks labeled `release-speed` work toward
them, and each measures its runs here to show what it saved.

## Measuring a run

```sh
node tests/ci/timings.mjs <run id>... [--top N]
```

It reads each run from GitHub's REST API through `gh` (`gh run view --json jobs` has no step times) and prints, in
Markdown, the run's wall time (the first job's start to the last job's end) and a row per job: its total, how far over
the target it is, and its `N` longest steps (5 unless given). Find a run's ID with `gh run list --workflow CI` or
`--workflow Release`. Its unit tests are `tests/scripts/ci-timings.test.mjs`, on a real run saved in
`tests/ci/samples/`.

## Baseline, 2026-12-14

### CI

Each job's total. The last three green runs on the sprint branch, `remote-projects`, ran on the build cache `main`
saved, with cargo-nextest already installed pre-built (ATM-1000). The `main` run is the 0.49.0 merge's, before
ATM-1000, and compiled nearly everything again (cold).

| Job | 49177208913 | 49165582852 | 49159641510 | `main`, 0.49.0 (49074385613) |
|---|---|---|---|---|
| Rust (Windows) | **14m 12s** | **11m 25s** | **13m 05s** | **34m 51s** |
| Rust (macOS) | **10m 04s** | 7m 00s | 5m 21s | **25m 21s** |
| Rust (Linux) | 4m 54s | 5m 12s | 5m 21s | **20m 28s** |
| Playwright regression suite | 9m 11s | 9m 20s | **12m 34s** | **12m 34s** |
| atm for the e2e suite | 2m 39s | 2m 39s | 2m 18s | 2m 56s |
| Lint, unit tests, build freshness | 1m 57s | 2m 36s | 2m 10s | 2m 54s |
| cargo-deny | 23s | 25s | 33s | 24s |
| Wall time | 14m 12s | 12m 10s | 14m 56s | 34m 51s |

Over the target in bold. Where the time goes in the jobs over it:
- **Rust (Windows), warm:** the CLI suite (5m 36s to 6m 14s) and `cargo nextest run`, compile and tests (2m 47s to
  4m 28s). The rest (clippy, the build, the cache) is under a minute each.
- **Every Rust job, cold (`main`):** `cargo nextest run` compiles the tests (8m 24s Linux, 10m 07s macOS, 11m 35s
  Windows), clippy compiles again (5m to 7m 42s), and installing cargo-nextest from source took 2m 53s to 5m 06s
  (ATM-1000 since removed it). The CLI suite adds 1m to 6m.
- **Playwright:** the e2e specs themselves, 7m 26s to 10m 12s.

### Release

| Job | v0.49.0 (49074454929) | v0.48.0 (47312891664) |
|---|---|---|
| The app (universal DMG) | **32m 10s** | **25m 57s** |
| Build (x86_64-pc-windows-msvc) | 6m 01s | 3m 58s |
| Build (x86_64-apple-darwin) | 5m 55s | 4m 40s |
| Build (aarch64-apple-darwin) | 5m 39s | 4m 05s |
| Build (x86_64-unknown-linux-gnu) | 3m 58s | 2m 43s |
| Build (aarch64-unknown-linux-gnu) | 3m 28s | 2m 41s |
| The tag is main's version | 11s | 11s |
| Draft the GitHub release | 11s | 23s |
| Tag to draft (wall time) | **32m 40s** | **26m 46s** |

The app's job is the whole wall time: compiling the app (19m 22s and 16m 45s) and the universal atm CLI it carries
(9m 43s and 6m 19s), which the macOS build jobs had already built for each architecture in 4 to 6 minutes. Signing
and notarizing the app and its DMG takes about 2 minutes. Every other job is under 6 minutes, with no cache (the
release workflow has none).

## What it points to

- **Release:** the app's job rebuilding atm from nothing is 25 of its 26 to 33 minutes. Reusing what the build jobs
  made, and building the app in parallel with them, is what can bring a tag to its draft under 10 minutes (ATM-1006).
- **CI cold:** compiling the workspace twice (clippy, then the tests) is the largest cost after a cache miss (ATM-1001),
  and a branch's first run after `Cargo.lock` changes is a miss while only `main` saves the cache (ATM-1003).
- **CI warm:** only Windows stays over, by its CLI suite and its tests, about 9 to 10 minutes of its 11 to 14; running
  them split across machines is ATM-1004. Playwright is at the line and went over once.
