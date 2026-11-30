+++
id = "01a22eb3-62d9-7689-bedb-34d7f51383ca"
number = 204
title = "cargo tauri dev: no white window after a reload"
status = "approved"
tasks = ["ATM-820"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T23:03:57Z
updated = 2026-11-30T23:09:45Z
+++

`cargo tauri dev` went white a few seconds after start, and never recovered.

- **Cause:** when `watch:page`'s first build wrote the page, the Tauri CLI's server reloaded the window at its current route (`/projects/<id>/board`). For an address that isn't a file it falls back to `dist/index.html` (tauri-cli 2.12.4, `builtin_dev_server.rs`), which atm's build doesn't write, so it answered an empty 404.
- **Fix:** `watch:page` copies the page to `dist/index.html` after each build. `finish-page.ts` removes it on every build, so the app's bundle (which embeds all of `dist/`) never carries it. The Tauri guide says so.
- **Checked:** unit tests of the copy and its removal. A real `watch:page` run wrote `index.html` identical to the page, and a plain `build:page` then removed it. `pnpm run check` passes.

Worth a try: `cargo tauri dev`, then wait past the first rebuild, and save a file under `dashboard/src/` to see a later reload too.
