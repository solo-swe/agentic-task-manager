+++
id = "01a277e0-fdb6-754c-ac50-6b3059d7b015"
number = 415
title = "A remote project’s images load in the app"
status = "approved"
tasks = ["ATM-1064"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T04:06:03Z
updated = 2026-12-15T04:08:10Z
+++

In the app, a remote project's images (a document's relative images, images in task text, its logo) never loaded. `api/images.ts` read them with `ipcFetch`, the app's own commands, which refuse a remote project's ID (`<id>@<machine>`). It now reads them through `browserFetch`, the transport every other request uses, which sends a remote project's route to its machine (`api/remote.ts`).

To check:
- `dashboard/src/lib/api/images.ts`: `browserFetch` in place of `ipcFetch`, in `appFile` and `imageSource`. In the browser nothing changes: both still return before asking.
- `tests/unit/images.test.ts` stubs the transport, with a new case for a remote project's file.
- The test report, `docs/test-reports/ATM-1064/report.md`, from the remote harness. Before the fix, both of a document's images in alpha on box were at width 0. After it, the document's two images and ALPHA-4's image load, at 512 px.

Not seen: a remote project's logo, which goes through the same `imageSource`. The harness's projects have no logo.
