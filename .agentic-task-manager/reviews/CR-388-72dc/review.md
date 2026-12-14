+++
id = "01a273e8-a617-7736-8f14-5e3616b072dc"
number = 388
title = "The webapp lists remote entries as open it in the app"
status = "approved"
tasks = ["ATM-1043"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T09:35:56Z
updated = 2026-12-14T09:59:14Z
+++

The web dashboard lists a workspace's remote projects as *on <machine>: open it in the app*, without their pages; `atm serve` reaches no other machine.

**What to check**

- atm-db: the workspace store reads a workspace's machine groups (`machine_groups`), tested on both backends.
- atm-lib: `remote_entries` lists each entry with its machine's name (its ID when the machine is gone); an entry of a kind this atm doesn't know is left out. The listing's stamp holds them, so the `ETag` moves when one is added or its machine renamed.
- The projects route and the app's `list_projects` both answer `remote` beside `projects` (the agreement test holds them equal).
- Dashboard: `remoteFrom` reads the list defensively (an older server sends none); `RemoteProjects.svelte` shows a row each under the Overview's cards, text only, no link or button.
- `docs/multi-project-api.md` §3 documents the field.

**Tests**: the route's test with a remote entry, the listing's, the store's, the load tests, a component test of the rows, and an e2e test. Unit coverage is 100% in every crate.

**Test report** with screenshots: `docs/test-reports/ATM-1043/report.md`.
