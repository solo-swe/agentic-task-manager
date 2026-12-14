+++
id = "01a275cd-91d6-74de-aac5-a64cd13f678d"
number = 401
title = "The CLI says why a machine's connection stopped"
status = "approved"
tasks = ["ATM-1054"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:25:36Z
updated = 2026-12-14T18:26:18Z
+++

ATM-1049's F4: with a machine's host key changed, `atm machine projects <m>` said *the link to the remote was lost* (the call's error), where the app says the key changed and what to do.

## The change
- `LinkState::stopped()` (atm-lib `remote.rs`): the states the connection doesn't leave by itself (atm not running there, versions, host key unknown or changed, sign-in, platform, install, failed).
- `call_failure_in(machine, error, now)`: a call lost (`LinkLost`, `Canceled`) under a stopped connection is told in that state's words; anything else as `call_failure` tells it.
- `after_loss(states, within)`: the state once a call was lost: the one it is in, or, while it is still connected, connecting or installing, the first one past that within `LOSS_TOLD_WITHIN` (2 s), since corridor can fail the call before it says why.
- `Machines::request` uses them when a call is lost, so every CLI command that asks a machine says it.

## To check
- The 2 s wait only happens when a call was lost while the connection still looked up. A lost call with a reconnecting connection still says it was lost.
- Tests: the mapping for each stopped state and each loss, a state that goes on, a refusal that isn't a loss, the wait (at once, the next state, timed out), and `Machines::request` on a fake link stopped on a changed key. The ATM-1049 rerun checks it against a real changed key.
