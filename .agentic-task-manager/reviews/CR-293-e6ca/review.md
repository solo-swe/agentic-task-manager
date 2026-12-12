+++
id = "01a26145-cf9e-7642-8605-63d32440e6ca"
number = 293
title = "The dashboard server’s record and whoami answer typed"
status = "approved"
tasks = ["ATM-931"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T18:44:54Z
updated = 2026-12-10T19:58:33Z
+++

The dashboard server's record is now typed, as CR-290 asked: "started -> Instant, record -> ???".

What to check:
- `crates/atm-common/src/server_record.rs` has two types:
  - `ServerRecord`, the `server.json` the server writes: `pid: u32`, `port: u16`, `version`, `build`, `plugin_root`, `home`, and `started_at: Instant`.
  - `ServerIdentity`, a whoami answer: `pid`, `port`, `version`, `build`, `home`, and the `folder` that an atm 0.10–0.14 per-project server names.
- Both are read with serde, leniently. Only the pid and the port are required (whoami also needs `atm` true). Any other field of the wrong type is read as absent. A start time with a fraction of a second or an offset is read to the second.
- atm-api writes both from `ServerFacts` (`write_record`, `identity`). `whoami` returns a `ServerIdentity`.
- `atm service` (`maintenance.rs`) no longer reads any field by key. `started_as_recorded` compares a process's start `Instant` with the record's `started_at`, within `RECORD_SLACK`. The old per-project record that the migration removes is a `ServerRecord` too.

Behavior: the files and the output are unchanged.
- A record whose pid or port isn't a number is no longer a record. It used to be a record with no pid and port 0, which nothing could reach.
- A start time with an offset is now read; it used to be refused.

Checks: clippy is clean; 2195 tests pass; the repository checks pass (838); the CLI suite has 0 failures.

Also in this commit: ATM-930 is noted as skipped in the handoff and the diagram, as you decided.
