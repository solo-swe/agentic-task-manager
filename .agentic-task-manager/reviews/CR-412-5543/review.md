+++
id = "01a27774-731d-779d-ab29-1334b81e5543"
number = 412
title = "The CLI suite runs in two shards on Windows"
status = "approved"
tasks = ["ATM-1004"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T02:07:30Z
updated = 2026-12-15T04:02:42Z
+++

On Windows, the CLI suite now runs in two shards on two machines. The Rust tests stay whole: the last CI run's numbers say they don't need splitting.

**What the numbers said** (run 49436827874, the first with ATM-1001's layout)
- Rust tests take 1m11s on Linux, 1m34s on macOS and 2m22s on Windows. A nextest partition would only add jobs and setup, so `--partition` isn't used. The task said "where a platform needs it", and none does.
- The CLI suite took 7m02s on Windows, against about 2.5 minutes elsewhere. That one is split.
- **Still over 10 minutes:** Rust build (Windows) at 17m23s, and the macOS and Linux builds at about 11.5 minutes. That's compiling, and sharding can't help it. It's the build-cache and runner tasks' to fix (ATM-1003, 1005 and on), not this one's.

**What to check**
- `tests/scripts/shard.mjs`:
  - `--shard=N/M` is read, and anything else is refused (`0/2`, `3/2`, `1`, …), so a typo never quietly runs nothing.
  - Files are dealt round-robin by name: each file runs in exactly one shard, and the shards differ by one file at most.
  - `run.mjs` prints `# shard 1 of 2: 19 of 38 files`.
- **Windows times, from that run's log**, dealt this way: 536 s of files in shard 1 and 524 s in shard 2. The long poles are scenarios (166 s) in one shard and serve (207 s) in the other. I expect each shard job at about 5 minutes, setup included, instead of 7. This push's CI run will show the real numbers.
- `ci.yml`:
  - The matrix has two Windows entries with `shard: 1/2` and `shard: 2/2`. The job's name and the suite's command take the shard through `format`.
  - Linux and macOS are unchanged: `CLI suite (Linux)` and `CLI suite (macOS)`.
- **`.github/rulesets/main.json`** requires `CLI suite (Windows 1/2)` and `CLI suite (Windows 2/2)` in place of `CLI suite (Windows)`. **It isn't applied on GitHub yet.** Once you approve, it needs applying, or the old required check waits for ever on `main`'s PR. I'll ask you before applying it.
- `ci-workflow.test.ts`:
  - It expands a matrix job's name by its entries' platform and shard.
  - Every shard of a split job must be required.
  - New: a split job lists every one of its shards, 1/M to M/M, and passes its shard to the suite. A shard left out of the matrix would be half the suite never running, with nothing failing.
- AGENTS.md's CI section names the shards.

**Tests**
- `shard.test.mjs`, 12 cases: 1, 2 and 3 shards each cover every file once, the deal order, more shards than files, and the refused options.
- Both shards run locally: 841 + 196 tests, 0 failures, the 1,037 of the whole suite.
- `pnpm run check`: 936 checks, svelte-check, eslint, prettier.
- actionlint isn't installed here, so this push's CI run is the real check of the workflow's expressions.
