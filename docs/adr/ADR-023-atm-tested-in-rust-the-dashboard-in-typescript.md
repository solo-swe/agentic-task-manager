# ADR-023: atm is tested in Rust, the binary too; the dashboard in TypeScript; the Node CLI suite retires

Status: accepted (2026-12-30, Hakan, CR-636). Tasks: ATM-1434 (the test kit and its first scenarios), ATM-1445 (the CLI
suite moved to the kit), ATM-1446 (the JavaScript tooling's tests to Vitest, the Node runner retired).

## Context

atm's tests run in three runners: Rust's (cargo-nextest) for each crate's unit and integration tests; Vitest and
Playwright for the dashboard; and Node's own runner (`node:test`, through `tests/scripts/run.mjs`) for the CLI suite,
about 60 files driving the `atm` binary as users run it. The store-switch scenarios (ATM-1434) were written there
first, and their review asked what the tooling should be.

The CLI suite tests a Rust program from JavaScript: it reads atm's JSON as untyped objects, field by field; what it
runs isn't seen by coverage; its known failures (`todo`) can start passing unnoticed; and `run.mjs` rebuilds what
nextest gives (a process per test, a watchdog, shards). The scenarios that matter most now, two clones and a remote
over time, are about atm's data, best checked against atm's own types.

## Options

1. **Keep the CLI suite on `node:test`.** No cost; untyped, unseen by coverage, its todos silent.
2. **Move the CLI suite to Vitest.** One runner for every JavaScript test; still untyped against atm, still unseen by
   coverage; `run.mjs`'s process, watchdog and shards rebuilt on Vitest's pool.
3. **Test atm in Rust, the binary too.** atm's tests sit with its code and types; nextest already isolates, times out
   and partitions; the dashboard keeps TypeScript.

## Decision

**3.** Each product is tested in its own language: atm (its crates, its binary and the app's commands) in Rust under
cargo-nextest, the dashboard in TypeScript under Vitest and Playwright.

1. **The binary's tests** are one test target, `crates/atm-cli/tests/cli/` (one binary, modules inside, so the
   suite compiles once), driving the real `atm` (`CARGO_BIN_EXE_atm`) in folders of their own, on a shared **test
   kit**: a remote and its clones, each clone's atm and git, typed reads into atm's types (`Task`, `ReviewHeader`),
   going offline and back.
2. **Names say the case and what should happen**: a module per situation, a function per expectation
   (`converting_online_should_keep_the_first_clones_newer_tasks_and_reviews_in_both_clones`), no comments.
3. **Known failures fail when fixed**: `known_failure("ATM-1437", || …)` passes while its scenario fails and fails once
   it passes, so the marker can't outlive the fix.
4. **No test of atm's binary is added to `tests/scripts/` from now on.** Its files move to the kit one by one, as a
   task touches them or a few a sprint; its scenario files become tables of Rust tests.
5. **The JavaScript tooling's tests** (the Vite dev server's API, the sandbox's verdict, packaging) move to Vitest's
   checks project. When `tests/scripts/` is empty, `run.mjs` and `cargo make integration-cli` retire, and CI's CLI
   suite jobs fold into the Rust test jobs.

## Consequences

- A scenario reads atm's output into atm's types: a field gone or changed fails it, not only a string that differs.
- The binary's runs are on coverage's instrumented build (`cargo make integration-rust`), so the combined check
  (`coverage-combined`) sees the adapters they reach; the unit floors stay the unit tests'.
- nextest's process per test, `slow-timeout` and `terminate-after`, and `--partition` replace `run.mjs`'s
  per-file process, watchdog and Windows shards.
- For a while the binary is tested from two places, the kit and the CLI suite, until the move ends.
- The serve tests need an HTTP client in Rust: a small one over `std::net`, or a dependency, asked for first.
