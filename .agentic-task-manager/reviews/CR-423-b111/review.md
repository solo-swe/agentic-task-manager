+++
id = "01a27b12-3b21-77b5-b9fe-c3739a9eb111"
number = 423
title = "sidedb repository seeded, 0.0.0 on crates.io"
status = "approved"
tasks = ["ATM-1066"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T18:58:42Z
updated = 2026-12-15T19:45:35Z
+++

ATM-1066 (A0): sidedb's repository, bootstrapped. Most of the work is outside this repository. What to check:

**In `solo-swe/sidedb`** (https://github.com/solo-swe/sidedb, first commit 7e0311c):
- `docs/design.md`: this repository's `docs/sidedb-design.md`, its links to atm's docs made absolute (they point at atm's `main`, so they work once this release merges), and its plan pointing at its own task list.
- `README.md`: the model in a paragraph, "early days", links to the design and the spike.
- `AGENTS.md` and `docs/guides/rust.md`: atm's adapted for a single library crate (no layers, no dashboard; `thiserror` only, no `anyhow`; synchronous; `loro` pinned exactly).
- `.githooks/`: atm's commit-msg hook against AI attribution, turned on in the clone.
- `.agentic-task-manager/`: key `SDB`, workflow `direct`, sprint `0.1` with SDB-1 to SDB-11 (S1 to S11, with their dependencies).
- `Cargo.toml` and `src/lib.rs`: the placeholder, Apache-2.0, `unsafe_code` forbidden, clippy pedantic denied.

**On crates.io:** `sidedb` 0.0.0, published 2026-12-15 (https://crates.io/crates/sidedb).

**Here:** `docs/sidedb-design.md` no longer names a `claim` kind (claims went in CR-422 round 13).

Choices made without asking: the key `SDB` and the `direct` workflow.
