+++
id = "01a272e2-c006-74de-87a0-c0037b039b47"
number = 379
title = "CompMD part of the page policies from cspFor"
status = "approved"
tasks = ["ATM-1029"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T04:49:52Z
updated = 2026-12-14T05:41:11Z
+++

atm no longer writes what a host page must allow for CompMD by hand. The dashboard's CompMD build asks `cspFor` for each origin atm serves the bundle at, and writes `dist/compmd-csp.json` (`dashboard/build/compmd-csp.ts`). Each host adds those sources to its own part:
- atm serve: `page_csp`
- the app: build.rs, through `TAURI_CONFIG` for `generate_context!`
- the dev server: asks `cspFor` live
- the e2e server: `csp.mjs`

What to check:
- `crates/atm-common/src/dashboard.rs`: `OWN_POLICY` is atm's own part. `page_csp_with` adds CompMD's sources with the page's origin put in. A malformed file reads as no CompMD part.
- **atm serve's policy is narrower than before.**
  - frame-src is the bundle's folder, not all of `/assets/compmd/`.
  - The runtime is loaded by its path, `/assets/compmd/<version>/compmd.js`, not by its folder.
  - No source reaches `packs/`, as CompMD's hosting rules say.
- `app/src-tauri/build.rs`, `with_compmd_policy`:
  - The workspace forbids `unsafe`, so build.rs can't use `set_var`.
  - The merged policy goes to `generate_context!` through `rustc-env`, and to the asset-cache codegen directly.
  - A `TAURI_CONFIG` already given is kept: the Windows test build's debugging port still worked.
  - `tauri.conf.json` now holds atm's own part only, and has no frame-src of its own.
- `the_windows_csp_is_strict` reads the policy the app was built with. It is atm's own part plus exactly the file's sources, and stays strict whatever CompMD asks.
- `docs/security-architecture.md`: I13 and I26 updated, plus a new ATM-1029 section after CompMD 1.0.0.

Test report: `docs/test-reports/ATM-1029/report.md`. On Windows, MER-1's diagram draws in CompMD's frame under the merged policy. All 726 functional e2e tests run under the new server policy and pass.
