+++
id = "01a2627d-20d1-74f6-8e44-e938ee32d730"
number = 301
title = "glib 0.18's advisory: rechecked, the alert dismissed by the user"
status = "approved"
tasks = ["ATM-938"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T00:24:57Z
updated = 2026-12-11T00:25:07Z
+++

GHSA-wrw7-89jp-8q8g (glib 0.18, `VariantStrIter`). No stable Tauri moves off gtk 0.18: Tauri 2.12.7 is still on it, and only Tauri 3's wry 0.58 uses gtk 0.19. Nothing in the tree calls `VariantStrIter`.

The commit rechecks this and updates `deny.toml`'s comment on the RUSTSEC-2024-0429 ignore, which names what to watch for: a stable Tauri on gtk 0.19 or later, when the ignore goes.

You said you would dismiss the Dependabot alert on GitHub as tolerable risk. There is nothing else to change here.
