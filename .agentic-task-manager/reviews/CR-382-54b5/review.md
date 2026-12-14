+++
id = "01a27375-22ce-7316-8d58-8b3e480254b5"
number = 382
title = "The older remote designs updated to the remote access design"
status = "approved"
tasks = ["ATM-1031"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T07:29:46Z
updated = 2026-12-14T08:24:34Z
+++

The two older remote designs brought in line with the approved [remote access](docs/remote-access-design.md) design (its §9, and Appendix A.3).

- **[atm over corridor](docs/remote-bridge-design.md):** the status line says it is replaced in part. Each replaced section starts with a note saying what replaces it: §2 the one HTTP call, §3 corridor's bridge and `atm service`'s socket, §5 I39, §6's messages the REST routes, §8 settled, §9 the new tasks. §1, §4 and §6's list of use cases are kept.
- **[Remote projects](docs/remote-projects-design.md):**
  - §2.2: entries name the server's workspace (`workspace`, `default` when not given).
  - §2.1, §3.2: one route. A tailnet machine is a host like any other. corridor's `Target::host` item is dropped, and the machine must run `atm service`.
  - §3.3: corridor's *Installing* replaces *Setting up atm*. New failures: atm not running, and a version mismatch.
  - §3.4: the picker lists projects by the server's workspaces.
  - §4, §5.1, §5.2, §7, §9: the references now point to the new design, and the states table has two new rows.
  - §8: `--server-workspace` for `atm workspace add-project --machine`.
  - §11: a table of the new tasks, as links.

**To check:** that nothing in either document still describes the old host program as current.
