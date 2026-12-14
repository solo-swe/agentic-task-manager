+++
id = "01a272ac-d238-75f7-bc74-1089ca508499"
number = 377
title = "CompMD 1.0.0: packages and crates from 0.20.0"
status = "approved"
tasks = ["ATM-1028"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T03:50:58Z
updated = 2026-12-14T03:52:27Z
+++

CompMD 0.20.0 to 1.0.0 (ATM-1028), the way ATM-965 took 0.20.0.

- **Versions:** the five @compmd packages at 1.0.0 (with @compmd/host), and the compmd-host and tauri-plugin-compmd crates at =1.0.0 (with compmd-pack). The packs stay at Mermaid and wireframe 0.4.1, card and columns 0.3.0, still their newest. No dependency added or removed.
- **One code change:** compmd-host's types are non_exhaustive from 1.0.0, so atm's server builds the registry proxy's Options with its constructor and sets the pack size cap after (crates/atm-api/src/assets.rs), as the Tauri plugin itself now does.
- **What 1.0.0 changes:** the frames speak the sandbox protocol 9 (a light/dark switch reaches a frame in one message); compmd-host serves each frames' build the manifest names and keeps only registry releases whose tarball matched its integrity. From 1.0.0 a 1.x release only adds to CompMD's stable surface.
- **Unchanged:** cspFor and runCheck's frame-src rule, so embeds still show their confirmation and the player stays refused (ATM-1017 is blocked on CompMD for that; ATM-1029 takes the policy from cspFor).
- **atm docs compmd:** CompMD's spec/llms.txt at v1.0.0 is the same as at v0.20.0; only the copy's header moved.
- **docs/security-architecture.md:** a CompMD 1.0.0 section beside 0.20.0's.

Checked: the Rust tests of atm-api, atm-common and the app (137, 218, 556), clippy, the dashboard's unit (1723), integration (724) and checks (900), the e2e functional suite (727 passed; only the screenshots differ, as they always do outside Docker), and docs/tests/compmd-components.comp.md in this build's dashboard: the chart and the data table draw from the registry in 1.0.0 frames, both embeds ask before opening.
