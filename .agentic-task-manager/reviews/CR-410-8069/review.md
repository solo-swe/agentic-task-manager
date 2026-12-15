+++
id = "01a27762-2713-70ca-abb4-4e1457188069"
number = 410
title = "The Add machine dialog says which step of connecting failed"
status = "approved"
tasks = ["ATM-1060"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T01:47:30Z
updated = 2026-12-15T04:04:00Z
+++

Adding a machine whose first connection can't be opened now says which step failed, and what to check. Before, it said *the link to the remote was lost* every time.

**What to check**

- `crates/atm-lib/src/remote.rs`
  - `UnreachedHost::of` reads what ssh said (the reason in corridor's *reconnecting* state) as one of three cases: not found, refused, or no answer. It recognizes glibc's, macOS' and Windows' resolver words.
  - `first_connection_failure` turns that into words that name the machine. It falls back to `call_failure_in` for every other state.
- `crates/atm-lib/src/machines.rs`: `Machines::add` has a new arm for a connection lost while it first opens (`LinkLost`, `Canceled`). It waits for the state the connection goes on to, forgets the connection, and gives those words. Nothing is kept.
- **atm not running there:** the words now also say to install atm. Nothing at atm's socket covers both cases.
- **A version mismatch** now carries both protocol versions (`here`, `there`), taken from corridor's `Versions` (app or corridor). The words show them, and the page's `ConnectionState` type has the two fields.
- `MachineId::from_host`: an IP address is kept whole (`192-0-2-1`, `fe80-1`). A host name is still its first label.
- **The dialog:** every failure has a *How to set up a machine* link. It closes the dialog and opens Help at *Projects on another machine*. That topic now says what a machine needs and what each failure means.

**Tests**
- atm-lib:
  - the resolver words of each system;
  - each class of failure, and the fallback;
  - `add()` on a fake connection lost while retrying.
- atm-common: machine IDs from IPv4 and IPv6 addresses.
- The dashboard: a component test and an e2e test for the help link.
- Runs: the whole Rust workspace, 3028 passed. `pnpm run check`, and the server tests of the CLI suite.

**Test report:** `docs/test-reports/ATM-1060/report.md`. It covers:
- the real cases run on the remote e2e harness (not found, refused, no answer, auth, not running);
- the dialog's screenshots, dark and light.
