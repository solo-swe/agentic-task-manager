+++
id = "01a2297a-a1ee-72dc-987b-9d3c33d952bc"
number = 188
title = "ATM-782: glib advisory recorded, cargo-deny now checks unsound code everywhere"
status = "approved"
tasks = ["ATM-782"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-29T22:43:52Z
updated = 2026-11-30T01:55:10Z
+++

Dependabot alert 5 (glib 0.18.5, RUSTSEC-2024-0429): it stays, recorded instead of fixed.

- **No upgrade.** glib 0.18 comes only from Tauri 2's GTK 3 stack on Linux (gtk, webkit2gtk, wry, tao, muda). Tauri 2.12.5 is the newest stable release and still asks for gtk 0.18. ATM-560's analysis said the GTK 3 bindings never moved to a fixed glib, which was wrong: gtk 0.19.0 (gtk3-rs, 2026-09-08) is on glib 0.22. Tauri hasn't moved to it. §5 of the security doc now says so.
- **Not reachable.** No crate in the tree calls `VariantStrIter` (only glib itself names it), and atm's code has no glib.
- **Why cargo-deny passed.** The advisory is informational, "unsound", and cargo-deny reports unsound advisories only for the workspace's direct dependencies by default. `deny.toml` now sets `unsound = "all"`, which made it fail on this one advisory alone. RUSTSEC-2024-0429 is now in the ignore list with its reason.

For you: dismiss alert 5 on GitHub as "vulnerable code not used".

Checked: `cargo deny check` (advisories, bans, licences and sources all ok). No code or `Cargo.lock` change, so no CI Linux build is needed.
