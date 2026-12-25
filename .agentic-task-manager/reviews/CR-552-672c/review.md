+++
format = 2
id = "01a2af40-24d7-7300-b383-76a8f824672c"
number = 552
title = "Shortcuts 6c: Settings Keys, its refusals, x and Reset"
status = "approved"
covers = ["ATM-1326"]
author = "claude:1e915263"
reviewers = []
baseline = "e762ac5e8ac0d60a7ee26bac7c47eee1dfc5a83f"
created = 2026-12-25T22:09:06Z
updated = 2026-12-25T22:29:05Z
+++

Shortcuts 6c: Settings ▸ Keys (`/settings/keys`), the last part of §3.8.

- `lib/key-settings.ts` (pure): the rows (every action, grouped as the menus are, then Numbers, On every page, On a code review), the key a press records (modifiers then the key by its place; the numbers as their modifiers, recorded as a digit is pressed with them), the refusals, the browser's keys, and the changes kept (`withKey`, `withKeyMoved`, `withDefaultKeys`; a key set back to its default is no longer kept).
- Refusals as the key is pressed, saying why: another action has it (with Move it here: this action gets it, the other none); the system's (⇧⌘3 to ⇧⌘5, ⌘Q, ⌘Tab, ⌃⌘Q; Ctrl+Alt+Del, Alt+F4, Alt+Tab, any Win key); Esc, Enter, Tab or an arrow alone; Alt and a letter or digit, or Ctrl+Alt (AltGr), on Windows and Linux. A number pair counts with each of its nine digits.
- To check: a code review's keys may share a menu item's (they take theirs first on their page, ATM-1024: ⌘F and ⌘B do by default), but not one another's or q and ?.
- `KeysSection.svelte`: click a key and press another, Esc stops; × takes it away, Reset per action, Reset all for this family (the other family's changes kept). In a browser a key the browser takes is marked *in the app only*. The press stops at the field, so q or ? don't act while recording. Saved through the customization.
- The section is in Settings' list and search, with a keyboard icon. atm serve's page paths have `settings/keys`. Help says the defaults can be changed there.
- `pressed` now knows Space.
- e2e: a key changed in Settings opens the quick add and q no longer does. `customization.spec` expects the `keys` field 6a added.

Checks: dashboard-check, unit (2,718), integration (1,000), coverage, atm-api's page tests; e2e inbox, customization, app and about specs (svelte) pass.
