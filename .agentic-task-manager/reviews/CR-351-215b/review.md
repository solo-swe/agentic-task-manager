+++
id = "01a26d9e-7da6-7517-b010-a48286a5215b"
number = 351
title = "CI on every branch except task-only pushes, nextest with no-fail-fast"
status = "approved"
tasks = ["ATM-993"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:17:13Z
updated = 2026-12-13T04:18:23Z
+++

CI on every branch's push and nextest with `--no-fail-fast`, as decided in CR-348 (question 1) and in your answer on ADR-014.

## What to check

- **`.github/workflows/ci.yml`:**
  - `on.push.branches: ["**"]` with `paths-ignore: [".agentic-task-manager/**"]`: a push of only task-folder files (a shared sprint's task starts, review files, the inbox) runs nothing, any other push runs everything.
  - The Rust jobs: `cargo install cargo-nextest --locked --version 0.9.152` (the version installed here; from crates.io, pinned, as cargo-deny is), then `cargo nextest run --workspace --locked --no-fail-fast` instead of `cargo test --locked`. The workspace has no doctests (`cargo test --doc --workspace` runs 0), so nothing nextest skips was running before.
- **ADR-015** (new) replaces ADR-014 §1.1's "named outside `dev/**`, so a push runs no CI"; ADR-014 points to it.
- **`ci-workflow.test.ts`:** two checks keep the triggers and the nextest step as they are.
- **AGENTS.md** (*When CI runs*), **`docs/ci-review.md`** (a "later" line) and **`docs/security-architecture.md`**'s 0.49.0 CI line: no permission changed, the build cache still saved from main only.

## Checks

- Repository checks: 893 pass (2 new).
- The push of this commit is the first run under the new triggers: its Windows and macOS jobs should list every failing test, which ATM-994 to ATM-998 then fix.
