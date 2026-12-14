+++
id = "01a26e91-32fd-7041-bb91-75f5e2d63e3d"
number = 360
title = "cross-spawn raised to 7.1.1"
status = "approved"
tasks = ["ATM-1010"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T08:42:19Z
updated = 2026-12-13T08:47:52Z
+++

cross-spawn's override in `dashboard/pnpm-workspace.yaml` goes from 7.1.0 to 7.1.1, which fixes Dependabot's high alert (command injection on Windows). The comment beside it gives the reason.

The lockfile was updated with one `pnpm install`. After that, `pnpm install --frozen-lockfile`, `pnpm run check` and the unit tests (1722) all pass.

What to check: the pin and its comment, and that the only lockfile change is cross-spawn.
