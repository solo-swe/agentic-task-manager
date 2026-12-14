+++
id = "01a275be-7bcc-76e7-9ed9-4dfd1248f791"
number = 400
title = "atm carries corridor's bridge builds"
status = "approved"
tasks = ["ATM-1052"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:09:07Z
updated = 2026-12-14T18:24:59Z
+++

ATM-1049's F2: atm-lib turns on corridor's `embedded-bridges`, so the CLI and the app upload the bridge to a
machine that can't download one.

## What to check

- **The workspace's corridor dependency** keeps default features off, and its comment now says why: the server side
  (atm-api) doesn't need the bridge builds.
- **atm-lib** turns the feature on, since both the CLI's `atm machine add` and the app open connections through it.
- **A new crate, `corridor-bridges` 0.4.0** (corridor's own), is in `Cargo.lock`. `cargo deny check` passes:
  advisories, bans, licenses and sources all ok.
- **Size:** the debug `atm` grew from 336.4 MB to 349.7 MB (+13.4 MB). That is the two Linux musl bridge builds,
  about the same in a release binary.
- **Verified** by `tests/remote-e2e/run.mjs --cli-only` on machines with neither curl nor wget (checked with
  `which` in the image). box and alt were added (*Installing corridor's bridge on box… Added box*), and 16 of 16
  steps passed. The machines' image no longer installs curl.
