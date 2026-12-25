+++
format = 2
id = "01a2af28-df0e-71e9-bf6f-8af6e8829b07"
number = 550
title = "The sidedb benchmark at 1,000, 10,000 and 50,000 tasks"
status = "approved"
covers = ["ATM-1090"]
author = "claude:1e915263"
reviewers = []
baseline = "a739e85e154044b395838d221d0e06e486518c8a"
created = 2026-12-25T21:43:41Z
updated = 2026-12-25T21:53:27Z
+++

The benchmark's numbers: docs/sidedb-benchmark.md has the 1,000, 10,000 and 50,000 rows, sidedb against the JSON store through git, search included (ATM-1166's ask).

They were measured and committed under ATM-1301 (approved in CR-547). This review is of the commit that completed the table, so ATM-1090 is decided on the numbers themselves:

- Are the three rows the ones the analysis (ATM-1073) needs?
- Search on sidedb grows faster than linear (19.1 s at 50,000): noted in the doc as the next thing to look into.
