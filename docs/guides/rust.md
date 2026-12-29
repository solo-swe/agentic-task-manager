# Rust guide

atm's own Rust rules, for the Rust port of atm-cli ([porting-to-rust.md](../porting-to-rust.md)) and the app
([better-way-to-distribute-atm.md](../better-way-to-distribute-atm.md)). General Rust idioms apply on top of these;
[AGENTS.md](../../AGENTS.md) has the development notes for the whole repository.

Written in American English, atm's output, names and comments alike: `labeled`, `canceled`, `license` (ATM-824).

## Toolchain and lints

- **Pinned toolchain** in `rust-toolchain.toml`. Upgrades happen in their own commit.
- **Edition 2024**, set once in `[workspace.package]`.
- **Lints** are set in the workspace `Cargo.toml` and inherited with `[lints] workspace = true`:
  - `unsafe_code` is forbidden. The one exception, approved (T-480): `atm-cli`'s `commands/detach.rs` calls the
    Windows API (`windows-sys`) so a background process doesn't inherit the caller's pipes; atm-cli therefore states
    the workspace's lints itself, with `unsafe_code` denied, and that module alone allows it, each call with a
    `// SAFETY:` comment. The second, approved by Hakan (ATM-1100, 2026-12-16): the app's
    `navigation/main_frame_macos.rs` replaces wry's navigation delegate's response method through objc2's runtime, so
    the app's main frame is guarded on macOS; the app states the lints the same way. Anything else unsafe is proposed
    first;
  - `clippy::all` and `clippy::pedantic` are on, with the few noisy pedantic lints allowed there, never in code;
  - warnings fail CI.
- `#[allow(...)]` in code needs a short reason next to it.

## Crates and modules

- **One crate per layer**, under `crates/` ([porting-to-rust.md](../porting-to-rust.md) §2): `atm-common`, `atm-db`,
  `atm-vcs`, `atm-lib`, `atm-api` and `atm-cli`, each depending only on what
  [layered-architecture.md](../layered-architecture.md) allows; the CLI, the REST API and the app are front ends, on
  atm-lib and atm-common only (ADR-003 §4: atm-lib opens projects): the API never depends on the CLI, and the CLI on
  the API only to enter the server (`atm _serve`, in the one `atm` binary). A crate can use only what its `Cargo.toml`
  declares, so the compiler checks the layer rule, and `tests/scripts/layers.test.mjs` checks the `Cargo.toml` files.
- **Module files:** `foo.rs` next to a `foo/` directory, never `foo/mod.rs`.
- **Visibility:** `pub` only for the crate's API; `pub(crate)` for the rest.
- **IDs are newtypes** (`TaskId`, `SprintId`, `ProjectId`, …), never bare `String` in APIs; so is every other value
  with a meaning (Naming and types, *Strongly typed*).

## Naming and types

The rules in [AGENTS.md](../../AGENTS.md) (Naming and types), as they apply in Rust:

- **Structs, enums, associated types and type aliases are concrete nouns:** what the data is, never what
  happened to it. `ExecutionReport`, not `Ran`; `SearchMatch`, not `Found`; `VerifiedPayload`, not `Validated`.
- **Strongly typed, no bare primitives:** a field, parameter or return value is a primitive (`String`, `&str`, `u32`,
  `i64`, `usize`, `bool`, …) only when what it models really is one: a count of items, an index into a slice, a byte
  buffer. Everything with a meaning of its own gets a type that says it:
  - **a string or a number with a meaning** is a newtype: `RoundNumber(u32)`, `LineNumber(u32)`,
    `CommentBody(String)`, `Snippet(String)`, `RecipeVersion(u32)`, as `TaskId` and `CommitId` are. It validates in
    its constructor, so a value of it is always a good one, and the compiler keeps a line number out of a round's
    place;
  - **a point in time** is atm-common's `Instant` (UTC, to the second, written as atm writes times), never a `String`,
    an `i64` of seconds, or `std::time::Instant` (a monotonic reading that can't be written down); a length of time is
    `std::time::Duration`; a calendar day is `Date`;
  - **text in a known format** is its type: `Markdown`, `RepoPath`, a URL type, never `String`;
  - **a yes/no about the domain** is an `Option` of what it records or an enum naming the states
    (`resolution: Option<Resolution>`, holding who resolved it and when, not `resolved: bool`), as the next rule says.
  In a design document's sketches too: a type a sketch names is the type the code will have.
- **No raw JSON** (ATM-1192): what atm reads, keeps and answers is a type of its own, serialized by serde, never a
  `serde_json::Value` or `Map` built by hand. Clippy refuses both (`disallowed-types` in `clippy.toml`) outside the
  places where raw JSON is the point, each allowed with its reason: jsongit (the JSON store), the lenient reading
  (`json_record`), the agent hooks (what a harness sends), the memory store the tests seed, and the tests. `--json`
  output is a type too, built where it is printed.
- **A newtype wraps a domain value** (an ID, a path, a version), never a `bool` or a status flag:
  `struct Ran(bool)` is written as a `Result`, an `Option`, or an enum that names the outcomes
  (`enum TaskOutcome { Completed, Skipped }`). A function that "did or didn't" returns that, not a wrapper.
- **Typestate is the one place for a past participle:** a zero-sized marker used only as a generic parameter
  (`struct Authenticated;` in `Connection<Authenticated>`), never a field, a value or a return type on its own.
- **Doc comments don't restate the name** (`/// Represents a seen item`): see Documentation.

## Dependencies

- **Ask first.** A new dependency is proposed to the user with the reason and the alternatives before it is added.
- Versions live in `[workspace.dependencies]`; crates use `dep.workspace = true`.
- cargo-deny must pass: licenses, advisories, bans.

## Command-line tools

- Every Rust command-line tool, spikes included, parses its arguments with `clap` using the derive API
  (`#[derive(Parser)]`, subcommands as an enum), following the command tree in
  [improving-atm-cli-ergonomics.md](../improving-atm-cli-ergonomics.md).

## Errors

- **Library crates** (atm-lib and the layers under it) define typed error enums with `thiserror`, one per crate or
  per area, with variants callers can act on.
- **Binaries** (`atm`, which also runs `atm serve`, and the app's `main`) may use `anyhow` to add context at the top
  level.
- **No `unwrap`** outside tests. **`expect`** only for a proven invariant, with a message saying why it can't fail,
  e.g. `expect("task IDs are non-empty by construction")`.
- Errors are safe to print to agents and to log: no credentials, no file contents beyond what the user asked for
  ([security-architecture.md](../security-architecture.md)).

## Async

- `common`, `db`, `vcs` and `lib` stay synchronous and do no hidden I/O beyond their interfaces.
- The REST API (`atm-api`) is async: `axum` on `tokio` ([porting-to-rust.md](../porting-to-rust.md) §3), as is the
  app (Tauri). Nothing below them is.

## Logging

- Libraries emit structured events and spans with `tracing`. Only binaries install a subscriber.
- Never log task text; log IDs, counts and timings.

## Documentation

- Every public item gets a `///` doc comment: what it does, and its arguments where not obvious. It never restates
  the item's name as a sentence (`/// Represents a task outcome` on `TaskOutcome`): it says the domain invariant, the
  lifecycle constraint or the non-obvious behavior the name can't. When the name says it all, say what a caller
  must know about it instead (when it is made, what it guarantees, what it refuses).
- Public functions that can fail have an `# Errors` section; key APIs have a runnable `# Examples` doctest.
- Each crate's `lib.rs` starts with a `//!` summary pointing to its design documents.
- No other comments unless the code can't say it: a non-obvious reason, an invariant or a link to a decision.

## Tests

- **Every case, not a coverage number** (AGENTS.md, Testing conventions): happy paths, failure modes, input classes,
  states and where they meet, each with its own test or a row in a table of cases. The coverage floor below is the
  guardrail, not the goal.
- **Unit tests stay with the code they test,** in a `#[cfg(test)] mod tests` at the bottom of its file, while the
  file reads well as a whole.
- **When the tests hurt the code's readability, they move out** to a file of their own, `foo/tests.rs`, declared at
  the bottom of `foo.rs` with `#[cfg(test)] mod tests;`. When that file grows large, `foo/tests/` holds one file per
  group of behaviors.
- **Integration tests** are in the crate's `tests/` directory, one file per area (e.g. `tests/sprints.rs`). An area
  that grows large is a directory, `tests/<area>/main.rs`, with a module per group. The scenarios in
  `tests/scripts/scenarios/` stay the shared check of behavior: the Rust `atm` passes them as the Python one does.
- **About 400 lines is a guideline for when a file reads badly, not a threshold.** Judge how the tests affect reading
  the code before splitting: 30 lines of code under 200 lines of tests is worth splitting, while 230 lines of code
  with 300 lines of tests may read fine as one file. Test data (fixtures, tables of cases) may be longer, in files of
  its own.
- **Property tests** with `proptest` for the merge driver, the status machine ([task-states.md](../task-states.md))
  and other algebraic code.
- **Benchmarks** use `criterion` and live in the crate's `benches/` directory. Targets are percentiles (e.g. p95),
  which criterion doesn't report: benchmarks record each iteration's time in `iter_custom` and compute the
  percentiles from the measurement-phase samples.
- **Shared fixtures** move into an `atm-test-support` crate once several crates need them.
- Test names say the behavior: `close_carries_unfinished_tasks`, not `test_close`.
- Rust crates keep at least 99% line coverage.
