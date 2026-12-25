+++
format = 2
id = "01a2af35-9606-7009-93a0-ae7ff2d48a50"
number = 551
title = "Shortcuts 6b: the page keys and hints read the keys in force"
status = "approved"
covers = ["ATM-1325"]
author = "claude:1e915263"
reviewers = []
baseline = "97da75fa20c7040915d736321c0a833e82020898"
created = 2026-12-25T21:57:34Z
updated = 2026-12-25T21:58:47Z
+++

[The design](docs/keyboard-shortcuts-design.md) §3.8, second part of three (ATM-1324 is 6a).

## Change

- **The defaults on the page:** `dashboard/build/generate.ts` writes the TypeScript of `crates/atm-common/schema/shortcuts.json` (6a's one source of the default keys) beside the vocabularies'.
- **The keys in force** are the defaults with the user's changes for this platform family. Everything that handles a key on the page reads them:
  - ⌘1 to ⌘9 and ⌥⌘1 to ⌥⌘9: the `sidebar_entries` and `project_tabs` modifier pairs;
  - the held-key hints, which follow the pairs;
  - `?`, q, and a review's n, p, c, Shift+C, ], [, v, its find and its sidebars;
  - the Keys list (`?`), which shows the keys in force.
- A key taken away does nothing. Help keeps the defaults.

## Tests

- Unit tests of each handler with a changed key and with a key taken away.
- The Keys list with a changed key.
- The generated defaults.
