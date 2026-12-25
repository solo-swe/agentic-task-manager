+++
format = 2
id = "01a2aedc-9b52-7676-ae8e-7ba36a129d88"
number = 546
title = "Shortcuts 5: Cmd+W on a project row blinks its number"
status = "approved"
covers = ["ATM-1323"]
author = "claude:1e915263"
reviewers = []
baseline = "db7dd5bf5ebe124bb59f9b23b45b95f359668118"
created = 2026-12-25T20:20:23Z
updated = 2026-12-25T21:41:36Z
+++

Shortcuts 5 (docs/keyboard-shortcuts-design.md §3.4): ⌘W on a project's row blinks its number.

## What it does

- **Close Tab with no tab named, on a project's row** (⌘W, Ctrl+W, Ctrl+F4, or File ▸ Close Tab):
  - The row can't close, so it stays shown. Its sidebar number blinks once instead, so the key is seen to have been heard.
  - On the collapsed rail the number blinks over the icon.
  - The waiting mark makes room for the number while it shows, as it does while ⌘ is held.
- **With reduced motion,** there is no blink: the number shows for the same 800 ms, then goes.
- **A tab named to close (its ×), or any other tab shown,** closes as before.
- **Help:** "A row is always there: ⌘W leaves it, blinking its number."

## Code

- `held-hints.svelte.ts`: `blinking` (a tab's ID), `BLINK_MS` (800) and `blinkEntry(id)`. Each blink restarts the timer.
- `tab-actions.ts`: `close()` with no ID and the current tab a row calls `blinkEntry` and closes nothing.
- `Sidebar.svelte`:
  - `shownNumber(tab)`: the number while ⌘ is held, or the blinking entry's.
  - The number gets `.blink` when it isn't held.
  - CSS: a one-shot keyframe (opacity 0 → 1 → 1 → 0) with `forwards`; none under `prefers-reduced-motion: reduce`.

## Tests

- **Unit:**
  - `tab-actions.test.ts`: on a row, it blinks and closes nothing; a named tab still closes; no row shown closes the active tab.
  - `held-hints.test.ts`: shown for 800 ms, then gone; a second blink takes over with its full time.
- **Component, `Sidebar.component.test.ts`:**
  - The blinking row's number alone, with `.blink`, in its mark's place.
  - While ⌘ is held: every number, and none blinks.
- **e2e, `app.spec.ts`,** with reduced motion and without:
  - Close Tab from the menu on the row: the row stays current and its number shows.
  - The computed animation is `none` with reduced motion and the blink keyframes without it.
  - Gone after 800 ms.
