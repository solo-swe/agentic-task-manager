+++
id = "01a27c60-a215-7065-88d1-564d50be7c05"
number = 425
title = "corridor 1.0.0, and a machine on another port"
status = "approved"
tasks = ["ATM-1069"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T01:03:57Z
updated = 2026-12-16T02:22:39Z
+++

corridor 0.4 → 1.0.0 (on crates.io 2026-12-16), with its first-connection fix: a missing bridge whose start command closed its input before its exit came is installed, no longer called a lost link.

What changed in atm for 1.0's API:
- `State::Reconnecting`'s `why` is a `LinkLoss` now: atm shows its `Display`, the same words as before.
- The new `State::WaitingForRemoteSide` (the bridge runs there, waiting for atm service's answer) shows as connecting.
- **A port other than 22 works now** (you asked): corridor 1.0 takes a port only in the destination, so atm gives ssh `ssh://user@host:2222` (an IPv6 address bracketed), where it refused the machine before. Host, user and port are checked as before, and the user's `~/.ssh/config` still says the rest.

To check:
- **A security invariant changed:** I27 in `docs/security-architecture.md` said a port other than 22 is refused; it now says it is given only inside the ssh URI. Your call.
- Both tests that flaked (`a_machines_connection_reads_gets_304s_and_is_refused_as_over_http`, `a_machine_without_atm_service_says_so`) passed 100 of 100 under `--stress-count`, with the workspace's tests running as load. Not yet tried with a real machine on another port.
