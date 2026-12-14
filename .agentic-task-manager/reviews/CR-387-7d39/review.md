+++
id = "01a273c3-60e8-75c2-be59-7689fe8e7d39"
number = 387
title = "A corridor client per machine, remote_request and the machines' states"
status = "approved"
tasks = ["ATM-1035"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T08:55:13Z
updated = 2026-12-14T09:23:02Z
+++

The client side of remote projects (docs/remote-access-design.md §5.3): one corridor connection per machine, the app's `remote_request`, and each machine's connection state told to the page.

## Where the clients live
In **atm-lib** (`crates/atm-lib/src/remote.rs`), the layer both the app and the CLI reach (ADR-003 §4). The runtime holds `MachineLinks`: each machine's connection, opened on first use and shared by every clone of the runtime, closed when its machine is removed. `Machines::link`, `Machines::request` and `Machines::watch_link` are what a front end calls.

## What to check
- `remote.rs`: the `MachineLink` and `LinkOpener` seam, `LinkState` (§5.2's states, read by the page as `{"kind": …}`) and its words (`EndpointUnavailable`: *atm isn't running on <machine>: run atm service start there (atm service install starts it at every login)*), `call_failure` (the handler's `too_large`/`bad_request` as atm's kinds, else the state's words), `RemoteRequest::call` (checked before any machine is reached), `ssh_destination`, `forwarded` and `tell_states`.
- `remote/corridor_client.rs`: the adapter (40 lines of code, in the coverage allowlist): `Client::<AtmProtocol>::connect(Target::ssh(…))`, its states forwarded.
- The app: `remote_request(machine, request)` → `{status, headers, body}` as `fetch` would get it; `subscribe_machine(machine, channel)` sends `{machine, state, words}` now and at each change, ended by `unsubscribe` or the window's end like the other subscriptions. Both in the manifest (`build.rs`) and the main window's capability. `MachineId` gets its TypeScript type.
- `docs/security-architecture.md` I27: the two commands, and what they reach.

## Two things to decide
1. **corridor's `Target::ssh` takes no port** (0.4.0: `host`, `user@host` or an ssh config alias). Rather than drop a machine's port, `ssh_destination` refuses a port other than 22 and says to add a `Host` entry to `~/.ssh/config`. Options: keep that; drop the port field from *Add a machine*; enable corridor's `direct-ssh` feature (`Target::direct`); or ask corridor to accept a port.
2. **No corridor test transport.** The task asked for unit tests "with corridor's test transport"; corridor 0.4.0 has no public one. The unit tests use the `MachineLink`/`LinkOpener` seam with a fake (`FakeMachineLink`, `FakeLinkOpener`, the memory runtime's `reaching`); corridor itself is in the integration tests over its `Local` transport: a read, a 304, a refused write (415), and a machine with no `atm service` (`EndpointUnavailable`).

## Tests
atm-lib `remote` and `machines` unit tests; the app's `commands::remote` tests (mock runtime); atm-api's two new integration tests. Clippy clean, `cargo make coverage-combined` passing, repository checks passing.
