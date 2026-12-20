+++
id = "01a28516-da94-75af-a7b7-507ccc45f0ed"
number = 441
title = "sidedb 0.1: evaluation, spike, and the design round 4"
status = "approved"
tasks = ["ATM-1108"]
author = "claude:04883633"
reviewers = []
created = 2026-12-17T17:39:57Z
updated = 2026-12-18T07:14:42Z
+++

sidedb 0.1.0 checked against atm's plan: its public docs read, a spike run on Linux and the Windows VM, and the design's round 4 written. The plan's tasks (ATM-1076 to ATM-1090) are edited once this is approved.

**The spike** (`docs/sidedb-0.1-spike.md`, code in `spikes/sidedb-0.1/`): go. Everything atm needs held on both systems:
- atm's kinds as a sidedb schema;
- "ready" as CEL, queried in under a millisecond at 10,000 tasks;
- two clones merging, with atm's hook deciding a status set apart;
- another process's write seen in about 94 ms;
- an older schema working beside a newer one;
- a store in an async server.

**One cost to raise with sidedb:** on Windows, a first push of 10,000 items takes 60 s (1.2 s on Linux), and a push of one change among them 2.7 s. sidedb starts no git process per item, so the likely cause is a temporary file per document, which Defender scans.

**What round 4 changes** (each marked *(round 4)* in `docs/git-ref-store-design.md`):
- sidedb's layout (`refs/sidedb/db/atm`, its own local store), not `refs/atm/data` and `.git/atm/items.sqlite`;
- sync by sidedb's schedule, run by the service's watch and by commands, with no scheduler of atm's;
- the schema built from atm's JSON Schemas, derived data in CEL, and data-model changes as lenses;
- the change feed in place of file watchers, file `ETag`s and the dashboard's polling;
- undo per field, since `revert_item` restores a whole item;
- key clashes found by a query after a pull;
- writes carrying atm's actor as their author;
- in the plan: A4 and A5 shrink, A3, A9 and A11 grow, and A13 (history and undo) is new.

**Questions** (§6): 9, undo in this plan or later; 10, file the two issues with sidedb?
