+++
format = 2
id = "01a2ac78-0d7d-7027-bfb6-87cf120dd34c"
number = 541
title = "The CLI stores through atm service: design"
status = "closed"
covers = ["ATM-1294"]
author = "claude:1e915263"
reviewers = []
baseline = "5c9961dfbb7230c974e7de15abe167916f90e2e7"
created = 2026-12-25T09:11:18Z
updated = 2026-12-25T09:40:58Z
+++

The design for task l of lean commands: with atm service running, a CLI command's task store calls go to the service's open store. A blocker review, before m1.

The shape: the rules stay in the CLI, and a served store forwards the Store trait's calls. A write sends the change set the rule made, and the service applies it under its own store's lock and checks.

To check:
- §3: which store a call reaches, matched by project ID, root and store line. Anything else is not served, and the command opens its own store.
- §4: a store that is behind. A read is answered from the store as it is now, found out through stamp(). A write is caught by its before-values.
- §5: the fallbacks, and why a write that may have landed is safe to run again.
- §6: security. It uses a socket of its own (store.sock), so corridor's socket and I39 stay as they are, and an app connected over SSH never reaches store calls.
- §8: four decisions for you. A separate socket rather than corridor's, Windows falling back for now, whether the reviews store goes through the service now or later, and the 2 s wait.

The invariant goes into docs/security-architecture.md with m1, once its checks exist.
