+++
id = "01a26341-aa2e-7719-8bdf-f9b8652d27c3"
number = 309
title = "The Rust coverage gate: floors per crate, the missed-lines report, the adapter allowlist"
status = "approved"
tasks = ["ATM-946"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T03:59:37Z
updated = 2026-12-11T04:20:04Z
+++

Step 1 of the plan to 100% unit coverage (option A): the gate. Round 2 adds one commit, `58829ba`, found while starting ATM-947.

## New in this round

- The gate reads cargo-llvm-cov's LCOV report instead of the JSON summary. LCOV gives each file's lines, so the report names the missed lines (`178-180, 189-197, …`), and `coverage-rust` no longer prints llvm-cov's own long table.
- A `#[derive(…)]` line isn't counted. 28 records (`json_record!`, serde's `remote = "Self"`) each showed their derive line as never run. llvm-cov lists only "unexecuted instantiations" of `<Record>::serialize::<serde_json::value::Serializer>` there, but every record write calls that function (`json_record!`'s `Serialize`), so it's a reporting artifact, not a missed case. No other derive line in the workspace has a coverage region.
- LCOV counts lines a little differently from the summary table (45,682 lines in all, against 49,101): 93.38% at `9f5544c`. The floors were raised to match.

## What to check (from round 1)

- `tests/coverage/report.mjs`, `unit` mode: each crate's line coverage against its floor in `tests/coverage/floors.json`. It fails under the floor, for a crate with no floor, and for a floor with no crate. It lists the files with missed lines and which, and the floors a crate is now above. `combined` mode: every adapter covered whole.
- The floors are in hundredths of a percent, cut down, and compared with the same cut.
- The allowlist (empty for now): an adapter is a file of its own, at most 40 lines of code, with `why` and `tested_by`. I tried it with the watcher: it reported the file over 40 lines and the lines no test ran.
- `Makefile.toml`: `coverage-rust` ends with the gate. `coverage-combined` runs after `coverage-rust` and `integration-rust` on the same build, and is in `ci`.
- AGENTS.md: how the gate works, and what may be an adapter.

## A question

GitHub's CI runs `cargo test`, not coverage, so the gate runs only in `cargo make dev` and `cargo make ci`. Should CI run `cargo make coverage-rust`? That changes a CI workflow, so I left it for you to decide.
