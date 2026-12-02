+++
id = "01a23443-47b0-721a-8d5f-dafe20e933b5"
number = 239
title = "The Dependabot alerts: npm fixed, glib still waits on Tauri"
status = "approved"
tasks = ["ATM-837"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T00:59:14Z
updated = 2026-12-02T01:17:48Z
+++

The 4 open Dependabot alerts on `main`. Three are fixed, and one stays open because no upgrade exists yet.

## Fixed: the dashboard's development dependencies
ESLint and typescript-eslint are the only things that pull in `cross-spawn` and `minimatch`. They run on developer machines and in CI, never in what ships. The overrides in `dashboard/pnpm-workspace.yaml` now pin the fixed versions:
- `cross-spawn` 7.0.6 → **7.1.0** (GHSA-ghv9-86vm-4v8m, critical). This is a new override; ESLint still asks for 7.0.x.
- `minimatch` 11.0.1 → **11.0.8** (GHSA-cf2h-pxjq-68xw, high; GHSA-c859-jr93-m5j4, moderate). The override was already there for an older advisory and now names all three.

The lockfile passes pnpm's supply-chain check. The `@testing-library/jest-dom` 8 line in the lockfile diff comes from main's Dependabot merge, which this branch took in first.

## Open: `glib` 0.18.5 (GHSA-wrw7-89jp-8q8g, moderate)
Nothing changes here. Tauri 2.12.7 is still on `gtk` 0.18 and `glib` 0.18.5, through wry, tao, webkit2gtk and muda (`cargo tree -i glib`). ATM-560 and ATM-782 already analyzed it (`docs/security-architecture.md` §5): nothing in the build calls `VariantStrIter`, and `deny.toml` ignores RUSTSEC-2024-0429 with that reason.

**Your call:** dismiss the alert on GitHub as "vulnerable code not used", or leave it open until Tauri moves to `gtk` 0.19.

## Docs
`docs/security-architecture.md` §5 records the npm fixes and the glib check.

## Checks
`pnpm run check`, 2,457 unit tests, 711 functional e2e tests and `cargo deny check` all pass. No Rust code changed, so I didn't run `cargo test` locally: CI runs it.

## Branch
0.46.0 is released, so this sprint works on a new branch, `dev/0.47.0`. It started from `dev/0.46.0` and then merged `origin/main`.
