+++
id = "01a27ce3-1f1b-763b-97fc-269cdfa74909"
number = 427
title = "The flaky first-connection test, fixed by corridor 1.0"
status = "approved"
tasks = ["ATM-1068"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T03:26:29Z
updated = 2026-12-16T03:26:35Z
+++

ATM-1068 had no change of its own: the flaky first-connection failures were corridor 0.4 calling a missing bridge a lost link. corridor 1.0 fixed it, taken in ATM-1069 (this range, already approved as CR-425).

Evidence (in CR-425): the probe of first connections lost calls on 3 of 1100 with 0.4, and on none of 3000 with 1.0. CI run 49701389587 is green.

Opened only so the task can be done, as you asked.
