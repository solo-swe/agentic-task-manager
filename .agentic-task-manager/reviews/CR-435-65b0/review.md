+++
id = "01a280e6-d9b3-73af-9723-aa2c33d765b0"
number = 435
title = "Remote data: connect-src opened, and the viewer fetches a document’s remote sources"
status = "approved"
tasks = ["ATM-1101"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T22:09:02Z
updated = 2026-12-16T22:54:26Z
+++

Guards 2 and 5 of the guards analysis: a document's remote data now loads, under atm serve and in the app.

**For your approval: this changes both page policies (CSP).** `connect-src` gets `https: http:`, in atm serve's page
(`OWN_POLICY` in `crates/atm-common/src/dashboard.rs`, the dev server's `DEV_OWN`, the e2e copy in `csp.mjs`) and in
the app's window (`tauri.conf.json`, release and dev). Nothing else in either policy changes. I13 and I26 and a new
paragraph in `docs/security-architecture.md` say what it opens: script already running in the page could send to any
web origin. The page's scripts are still only atm's own (by hash) and CompMD's runtime (by path).

**Grown in scope, as you chose:** opening `connect-src` wasn't enough, because CompMD's processor fetches nothing.
The viewer now does the fetching (`withRemoteData` and `fetchRemote` in `dashboard/src/lib/compmd.ts`):
- It asks CompMD's `sources` which URLs a document reads. Those are only `https:` ones, from origins CompMD's gate
  allows, which is every origin under `origins: "any"`.
- It fetches them through a new `webFetch` in the client layer (`api/http.ts`), never the IPC transport, with no
  credentials and no referrer.
- It caps them at 20 sources a document and 10 MB a copy, and reuses a copy for 5 minutes.
- A failed fetch is left out, so the data is the source's `fallback`, or null.
- Only project documents get remote data. Task text gets the dashboard's frontmatter (ATM-1102 changes that).

Check:
- that the limits (20 sources, 10 MB, 5 minutes) suit you;
- that `webFetch` belongs in `api/http.ts`, beside `browserFetch`.

Tests:
- Unit tests for both functions (every case, the limits at and past their edges).
- An integration test against CompMD's real processor: it lists the URL, and with the copy the rows render.
- The policy tests: atm-common, the app's `the_windows_csp_is_strict`, `serve.test.mjs`, the e2e security spec.
- The e2e suite passes. The only failures were the screenshots, which are meant for Docker.

Test report: `docs/test-reports/ATM-1101/report.md`. A CSV from `raw.githubusercontent.com` drew as a chart:
- under atm serve;
- in the Linux app, both for a local project and for one on another machine;
- in the Windows app (VM).

Each time it was one request, with no Referer.
