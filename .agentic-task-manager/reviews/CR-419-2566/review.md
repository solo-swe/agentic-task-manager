+++
id = "01a2787a-0c62-73f9-bb53-48d703422566"
number = 419
title = "Release: thin LTO over 4 codegen units, and a dry run to time it"
status = "approved"
tasks = ["ATM-1006"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T06:53:14Z
updated = 2026-12-15T08:09:21Z
+++

Your decisions in this task: thin LTO with 4 codegen units, the release still built from nothing (ADR-016 §1), and a dispatched dry run to time it.

## Where 0.50.0's release spent its 27 minutes
The two app jobs. macOS: the universal CLI 7m39s, the app's compile 16m02s, signing 2m04s. Windows: the CLI 7m19s, the app's compile 17m21s. The CLI-only Build jobs took 4.5 to 8 minutes.

## What changed
- **`Cargo.toml` `[profile.release]`**: `lto = "thin"`, `codegen-units = 4` (were `true` and `1`). Built from cold here with `-j 4`: the app 1m38s against 3m20s, its binary 51.4 MB against 46.4 MB. At that ratio the app jobs would take about 13 minutes instead of 27.
- **`.github/workflows/release-dry-run.yml`** (new): `release.yml`'s compile steps on a branch, dispatched only, read-only, in no environment (the release's secrets are all the `release` environment's, v* tags only, with no repository secrets), nothing signed, uploaded or drafted, and the app compiled without bundling.
- **`ci-workflow.test.ts`**: the dry run's trigger, permission, no secret, environment, upload, signing or draft; pinned actions and runners; and its steps equal to `release.yml`'s, word for word, up to each job's last compile, on the same platforms (a planted change was caught).
- `packaging/README.md` (what the release reuses: nothing; how to time it), `docs/security-architecture.md` (the dry run).
- **Not done:** the app jobs taking the CLI from the same run's Build jobs. The app's compile needs the CLI file there (`externalBin`), so the app job would wait for a Build job first, which makes the release longer, not shorter.

## Not measured yet
GitHub dispatches only workflows that are on the default branch (`gh workflow run` gave a 404 here). The dry run can be timed once the release PR merges (`gh workflow run "Release dry run" --ref main`), and 0.51.0's release is the real measurement. ATM-1008 measures every job against the 10-minute target after that. Likely result: about 13 minutes, so the app's compile is still over 10 (ATM-1009's question).

## To check
- That the release profile change is acceptable for users (a ~11% larger binary, thin LTO).
- The dry run's isolation from the secrets.
