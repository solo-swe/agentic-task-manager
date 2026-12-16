## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-16T01:25:55Z · c1
  flaky tests are not acceptable, dig in and find teh cause before moving further
  - **claude:04883633** · 2026-12-16T01:57:48Z · c2
    Agreed: my "100 of 100 under stress" proved nothing (0.4 passed 300 of 300 the same way). I dug in, and the cause is found, reproduced and shown fixed.

    **The cause, a race in corridor 0.4's supervisor (`src/client/supervisor/link.rs`):** both tests start with a fresh home, so the bridge isn't installed and the first connection's start command exits at once with 65 (missing). The test's first call is written to that command's stdin around the moment it exits. When the supervisor saw the failed write before stdout's end, 0.4 stopped as a lost link without reading the exit code, and failed the call with `LinkLost`, instead of installing the bridge and sending the call again. That is exactly CI's "box: the link to the remote was lost" on the first request (and the wrong error in `a_machine_without_atm_service_says_so`).

    **The fix, corridor 1.0** (commit 5b79480, "A missing bridge fails as not installed when a write fails first"): a failed read or write before the bridge's HELLO goes through the exit-code check, so 65 installs the bridge, and the calls waiting are kept for the next connection.

    **Measured**, with a scratch probe never committed (a first connection to a machine without the bridge, 20 calls over its first 5 ms):
    - corridor 0.4: 3 of 1,100 connections lost calls (26 calls).
    - corridor 1.0: 0 of 3,000 connections, all 60,000 calls answered. At 0.4's rate about 8 would have failed; 0 by chance is about 0.03%.

    **Left:** 1.0 waits at most 5 s for the exit code; past that a missing bridge would still read as lost. The missing-bridge command is one shell line that exits at once, so it isn't reachable in practice. Nothing in atm caused it, so atm's code is unchanged; ATM-1068 is closed by this once CR-425 is approved and CI is green.
