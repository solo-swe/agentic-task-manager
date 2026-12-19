+++
id = "01a288ea-d742-74ac-998d-71a3171f676f"
number = 449
title = "ADR-017: atm on sidedb"
status = "approved"
tasks = ["ATM-1076"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T11:30:21Z
updated = 2026-12-19T04:40:36Z
+++

ADR-017 records the design's §7 (atm on sidedb, rounds 1 to 5), with the three spikes' findings: Loro (ATM-1065), sidedb 0.1 (ATM-1108) and sidedb 0.2 (ATM-1125, still in review in CR-447).

**What it replaces:** ADR-013 §4's cross-machine coordination (the shared tier, its backends, C5), for every store, by the owner, worker and heartbeat; and for projects on sidedb, ADR-012 §5.2 and §5.3 (sync over git). ADR-012 §6's classes stay, carried out as resolve rules. ADR-012 and ADR-013 now name ADR-017 in their status lines, as ADR-015 names ADR-016.

**Where the 0.2 spike moved things,** the ADR follows it, so please check these against CR-447:
- §3, counts: aggregates on the sprint, with the task linked to it, rather than an indexed field and queries. Written as "settled in CR-447".
- §6, sync: 0.2's schedule is a per-replica setting and a due sync runs in any call. The "handle that never syncs" proposal is named but not filed.
- §7, undo: sidedb declined SDB-IN-3, so undo is atm's, at a sync's granularity.
- Consequences: 0.2's per-call cost (3 ms at 10,000 tasks).

**Left to ATM-974:** the owner and worker model's detail. The ADR records its shape only (§4).

**To check:** that each line of the design's §7 is in it, and that nothing here decides what the design left open (the default stays ATM-1073's).
