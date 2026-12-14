+++
id = "01a27456-6745-72a3-845f-4696a0029895"
number = 395
title = "atm machine and atm workspace add-project --machine from the terminal"
status = "approved"
tasks = ["ATM-1044"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T11:35:49Z
updated = 2026-12-14T16:15:21Z
+++

ATM-1044: machines and remote projects from the terminal.

## What changed
- **`atm machine list|add|projects|rename|remove`** (`crates/atm-cli/src/commands/machine.rs`), each the same atm-lib `Machines` call as the app's command.
  - `add` takes `<host> [--user] [--port] [--name]`. It prints the connection's states on stderr, each once as it changes. A tailnet approval prints its URL; `--json` prints no states.
  - An unknown host key's fingerprint is asked about on the terminal (`terminal_question.rs`). When atm's input isn't a terminal, the answer is no, so nothing piped can confirm a key.
  - atm-lib's calls are async, so atm-cli gains tokio and runs them on a current-thread runtime (`machine::block_on`).
- **`atm workspace add-project --machine M (PROJECT | --all) [--server-workspace W] [WORKSPACE]`**.
  - `--all` needs no connection.
  - One project is read through the machine's catalog, for its name and folder.
- **`atm workspace projects`** lists the workspace's remote entries after its local ones. `--json` gains `remote`.
- atm-lib: `remote_entries` is now `pub`, for the CLI.
- `docs/agent/commands.md`:
  - `atm machine list` is readable;
  - the rest connect over SSH and are the user's to run; no skill pre-approves them (`skills/claude-code.json` doesn't).
- `docs/security-architecture.md` I27 gains the CLI clause and its tests.
- `docs/remote-projects-design.md` §8 gains an as-built note.
- `tests/coverage/floors.json` gains `terminal_question.rs` as an adapter (it reads the terminal).

## Check
- The host-key flow in `machine.rs`'s `add`: the fingerprint is asked once, trusted only on yes, and nothing is kept otherwise.
- Output wording, text and JSON (`machine/tests.rs` has each case).

## Tests
- atm-cli unit tests in a `WorkingFolder` on `MemoryRuntime` with a `FakeMachineLink`: 13 new tests. They cover list, add, the host key confirmed and declined, approval, dry runs, refusals, projects, rename, remove, add-project and the remote entries in `projects`.
- `tests/scripts/scenarios/machines.json` (9) covers the parts without a connection. `projects.json`'s JSON expectation gains `remote`.
- cargo clippy is clean across the workspace. The atm-cli and atm-lib tests and the scenarios pass, and so do the repository checks.
- Not run: `cargo make coverage-rust`.
- The agent sandbox is due before the release PR, because `docs/agent/` changed.
