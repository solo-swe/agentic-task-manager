+++
id = "01a27a58-9986-706f-bf96-9167929c7069"
number = 420
title = "CompMD components: timeline border tokens, registry packs in the app, document data files"
status = "approved"
tasks = ["ATM-1070"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T15:35:56Z
updated = 2026-12-15T16:52:20Z
+++

CompMD components in the dashboard and the app, compared with compmd.dev in Docker (the report: `docs/test-reports/ATM-1070/README.md`, with screenshots of the web page and the app, local and remote).

## What to check

1. **The timeline's line** (`dashboard/src/app.css`). `--compmd-border-subtle` and `--compmd-border-strong` are now whole borders, as CompMD's spec §9.4 defines them. `--compmd-border-strong` was a bare color, so the timeline's `border-left` was invalid and drew no line. `tests/checks/compmd-theme.test.ts` holds the form.
2. **Registry packs in the app** (your decision: fetch from npm directly).
   - `registryOptions` in `dashboard/src/lib/compmd.ts` uses `fetch: "direct"` in the app and keeps the proxy under atm serve.
   - The window's `connect-src` (and `devCsp`'s) adds `https://registry.npmjs.org/`, never as a script source.
   - Why it failed: `@compmd/registry` refuses a proxy on another origin than the page's, and the app's proxy is on `compmd:`. So every registry pack fell back, in local and remote projects alike.
   - The new section in `docs/security-architecture.md` records the change and what npm now sees.
3. **A document's data files** (your decision: in this sprint).
   - `withDocumentFiles` reads the files a document's frontmatter names (`md.data`, a project document it imports, and their own), found with CompMD's `frontmatterOf`.
   - It reads them through the viewer's own source (the documents route, working copy or review revision), so nothing the viewer wouldn't open is read.
   - Never a path leaving the project, a URL, `host:`, a pack's file or an expression. At most 20 files.
   - The images-only files route is unchanged.

## Verified

- Unit, integration and checks tests pass, and so do the app's Rust tests, clippy and fmt.
- e2e: 753 functional tests pass, and the new data-file spec passes. The 67 failures are screenshot tests, whose baselines are Linux-only (Docker).
- Docker harness:
  - The web page shows every component, including the chart from the CSV.
  - The app shows the timeline, chart, badge, rating, sticky note and the data, on a local and a remote project, with no CompMD warning in the console.
