## (the review) · round 1 · t1
<!-- chain {"anchor":"review","resolved":{"by":"Hakan Serce","at":"2026-12-25T21:58:46Z"}} -->
- [x] **claude:1e915263** · 2026-12-25T21:57:50Z · c1
  Shortcuts 6b: the page's keys, the held-key hints and the Keys list now read the keys in force (the defaults with the user's changes for this platform family).

  - `dashboard/build/generate.ts` writes `.generated/dashboard/shortcuts.ts` (`DEFAULT_SHORTCUTS`) from `crates/atm-common/schema/shortcuts.json`, beside the vocabularies.
  - `lib/shortcuts.ts`: a `Keymap` (`keymapOf(changed, mac)`), and what reads it: `pressed` (exact modifiers; a letter or mark by the character it types, by the key's place with ⌥ or for a digit; a mark found by its character ignores Shift, so `?` works as ⇧ß in German), `modifiersHeld` and `numberPressed` for the number pairs, and the labels (`keyLabel`, `numberLabel`, `heldLabel`).
  - `lib/keymap.svelte.ts`: the keymap in force, derived from the customization and the platform.
  - Every handler takes it: `?`, q, a review's n, p, c, Shift+C, ], [, v, find and sidebars, ⌘1 to ⌘9 and ⌥⌘1 to ⌥⌘9, and the hints. A key taken away does nothing and its row is left out of the Keys list; a pair taken away shows no numbers.
  - `shortcutLabel` writes Windows and Linux modifiers in Ctrl, Alt, Shift order (`Ctrl+Shift+1`, as the tab keys read before; the menus the page draws now read `Ctrl+Alt+,` for Copy Link). New `modifiersLabel`.
  - Behavior change to check: CmdOrCtrl is now ⌘ only on a Mac and Ctrl only elsewhere (before, ⌘1 and the review's ⌘B and ⌘F took either).
  - Help keeps the defaults; its ⌘⌥B row is ⌥⌘B now, in the Mac's order.
  - e2e: WebKit on Linux says Mac in its user agent, so two find tests press the modifier the page reads (`commandKey` helper).

  Checks: dashboard-check, unit (2,668), integration (989), coverage, the Rust Help keys test; e2e app, reviews, documents and inbox specs in svelte (295 passed) and their @webkit tests (all pass after the helper; a scroll test failed once, then passed 3 of 3).
