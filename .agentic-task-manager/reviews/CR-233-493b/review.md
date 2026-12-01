+++
id = "01a23341-64c9-758f-a0ce-52cbfcbb493b"
number = 233
title = "atm under the Apache License 2.0"
status = "approved"
tasks = ["ATM-834"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T20:17:33Z
updated = 2026-12-01T20:28:47Z
+++

atm's license changes from MIT to the Apache License 2.0, from 0.46.0 on.

## What changes
- **`LICENSE`:** the Apache License 2.0's text, unchanged from apache.org's `LICENSE-2.0.txt`. The appendix's notice is filled in: *Copyright 2026 Hakan Serce*.
- **`Cargo.toml`:** `license = "Apache-2.0"`. Every crate and the app take the workspace's. The Homebrew formula says so too.
- **README:** the badge, the layout's note, and the License section. That section also says releases before 0.46.0 were MIT.
- **The footer and About:** they read the license from `Cargo.toml` and now show its name, `© 2026 Hakan Serce · Apache License 2.0`. A new `licenseName` turns the SPDX ID into a name; an unknown ID shows as "<ID> License", as before.
- **`docs/themes.md`:** the note on why a GPL-3.0 theme is left out (still incompatible).
- **CHANGELOG and What's New:** the 0.46.0 entries say so.

## What stays
- The themes' palettes and CompMD are MIT: those are their licenses, credited in their files.
- `deny.toml` already allows `Apache-2.0`; `cargo deny check licenses` passes.
- Historical docs that say MIT (the v4 requirements) describe atm as it was.

## For you to check
Relicensing is yours to decide as the copyright holder. All past contributions are yours, so no one else's consent is needed.

## Checks
Check, the unit tests (new: `licenseName`, and the real `Cargo.toml` reads `Apache-2.0`), the footer and About specs, `cargo deny check licenses`. The screenshots that show the footer are regenerated in the release (ATM-825).
