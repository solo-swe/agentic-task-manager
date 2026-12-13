+++
id = "01a25f51-3052-706f-baf5-c136d410f475"
number = 283
title = "A workspace's time from its runtime"
status = "approved"
tasks = ["ATM-920"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T09:38:06Z
updated = 2026-12-10T17:11:09Z
+++

A workspace's time from its runtime (ATM-920).

What to check:
- `Workspace`'s `clock` field is gone; `listing()` reads `self.runtime().clock()`.
- `listing/tests.rs`: `a_listing_counts_by_its_runtimes_day`, on `MemoryRuntime` with a clock advanced past midnight.

Checks: clippy clean, 1884 unit tests, 199 integration tests.
