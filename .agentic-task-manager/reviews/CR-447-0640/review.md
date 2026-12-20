+++
id = "01a288bf-fdca-778f-824e-ee0b324a0640"
number = 447
title = "sidedb 0.2 spike: the report"
status = "approved"
tasks = ["ATM-1125"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T10:43:33Z
updated = 2026-12-18T19:06:30Z
+++

sidedb 0.2.0's spike: 0.1's sections ported to 0.2, plus aggregates (16), database revisions (17) and what a call costs (18). Linux only, two runs.

To check:
- the result: go, with one cost to raise with sidedb (every call about 3 ms at 10,000 items, against 0.4 ms in 0.1; queries load every match);
- *What it changes in the design*: 1 (the task links to its sprint again, counts as aggregates) and 3 (a due sync runs in any call, a read included) are the big ones;
- *For sidedb*: four proposals, none filed; they go to sidedb's inbox only on your word;
- Windows wasn't run (the VM is in Docker): say if you want those numbers.
