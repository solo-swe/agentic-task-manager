+++
id = "01a26951-ed3f-76fd-baa0-b9ebf8fcb7ca"
number = 342
title = "ATM-966: the app embeds the CompMD the page asks for"
status = "approved"
tasks = ["ATM-966"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T08:15:06Z
updated = 2026-12-12T08:27:05Z
+++

**Why the app showed "Cross-origin script load denied" over a review's description.** The app embedded whichever CompMD runtime `dashboard/dist/assets/compmd/` held. A page built alone asks for the CompMD version that is installed, so once ATM-965 moved CompMD from 0.17.0 to 0.20.0 the page asked for 0.20.0 while the app still had 0.17.0. The page is built alone by `pnpm run build:page`, and by `watch:page`, which `cargo tauri dev` runs. The `atm:` scheme answered 404, and WebKit reported that as a cross-origin denial.

**To check:**
- `app/src-tauri/build.rs`: `compmd_version()` reads the version from `dashboard/node_modules/@compmd/processor/package.json`, the same file the page's build reads (`dashboard/build/compmd.ts`).
  - `embed_assets(version)` embeds that version's runtime alone.
  - When `dist/` doesn't have that version, the build stops and says which version it has instead. I checked this by renaming the folder to 0.17.0 for one build:

    ```
    …/dashboard/dist/assets/compmd has no CompMD 0.20.0 (compmd.js), the version the page asks for (it has 0.17.0): run `pnpm run build` in dashboard/ first (`build:page` and `watch:page` build the page alone)
    ```

  - CompMD's bundle (`tauri_plugin_compmd::build::bundle`) is taken from the same version's folder.
- `serde_json` is now a build dependency, to read the `package.json`.
- The task's first part, refusals carrying `Access-Control-Allow-Origin: *` and `nosniff` so the page names what was missing, came in with a979370 (CR-340). The CHANGELOG entry covers both.

**On the Mac:** run `pnpm run build` in `dashboard/` once, then build the app. `cargo tauri dev` then works, since its watch rebuilds only the page.

**Checks:** app clippy, the app's `assets` tests (7 pass), `cargo fmt`.
