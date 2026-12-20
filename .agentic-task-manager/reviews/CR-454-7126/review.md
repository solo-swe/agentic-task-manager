+++
id = "01a28af4-4b26-70a7-a2a5-e3f1bd3f7126"
number = 454
title = "sidedb 0.3 spike: the report"
status = "approved"
tasks = ["ATM-1126"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:59:55Z
updated = 2026-12-18T21:19:47Z
+++

sidedb 0.3's spike and its report: `docs/sidedb-0.3-spike.md`. The code is `spikes/sidedb-0.3/`, 0.2's spike counting and listing IDs with the new `Items::count` and `Items::ids`.

**Result: go, and 0.2's cost is gone.**
- A call's cost is flat: a read takes 0.03 ms at 1,000, 10,000 and 30,000 tasks (0.2: 0.43, 2.7, 9.1 ms). A status change at 10,000 takes 0.24 ms (0.2: 3.5 ms; 0.1: 0.4 ms).
- Counting 10,000 matches takes 0.43 ms with `Items::count`, against 210 ms loading them.
- The server's 200 requests take 28 ms (0.2: 340 ms), 1,000 links 0.45 s (0.2: 4.5 s), and a sprint's counts by queries 1.5 ms (0.2: 60 ms).
- Every section that held in 0.2 still holds. Git is as in 0.2.

**What to check**
- *What it changes in the design*: the per-call caveat goes; a filter's count and long lists use `count` and `ids`; the sprint's counts stay aggregates.
- The small finding in *Measured*: an item's second and later changes cost about 0.1 ms more than its first. That is what made "sync manual" look slower, in 0.2's table too.

**Not run:** Windows, which needs the Windows VM started. The probe and the pushes are ready for it. Also macOS.

**For sidedb:** SDB-IN-8 and SDB-IN-9 can be closed, on your word. 0.2's proposals 3 and 4 are still unfiled, and there's nothing new.
