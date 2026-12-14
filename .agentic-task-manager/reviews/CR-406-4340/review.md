+++
id = "01a27605-c720-75ea-8008-ea97252f4340"
number = 406
title = "The CLI says a machine isn't answering when its connection can't be opened"
status = "approved"
tasks = ["ATM-1057"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T19:26:59Z
updated = 2026-12-14T19:29:07Z
+++

A call lost while its machine's connection is still going says what the connection is doing, never corridor's *the link to the remote was lost* (ATM-1049's F7).

**What to check**
- `call_failure_in` in `crates/atm-lib/src/remote.rs`, the state `after_loss` found after its 2 s wait:
  - retrying: *box isn't answering (<why>): try again once it is back*, with ssh's reason;
  - still connecting or installing: *box isn't answering yet: its connection is still opening, try again in a moment*;
  - connected again: *box's connection dropped during the call and is back: try again*;
  - offline, waiting for approval, and every stopped state: that state's own words (ATM-1054's, unchanged).
- The error stays `Failed`, so the app still treats a lost write as one that may not have been made.
- Tests: ATM-1054's *as before* test is replaced by a table of each still-going state's words (each never the old ones), plus a machines test of a request lost while retrying. atm-lib 943, the CLI 350, atm-api 161 and the app 235 pass; clippy and fmt are clean.

**Checked against Docker machines:** box restarted, then `atm machine projects box` at once said *box isn't answering (ssh: connect to host box port 22: Connection refused): try again once it is back*. A moment later the same command listed its projects. ATM-1049's report (F7) says so.
