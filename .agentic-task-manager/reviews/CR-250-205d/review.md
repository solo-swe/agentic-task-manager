+++
id = "01a235fd-b7da-7605-8556-ce9fa7cd205d"
number = 250
title = "Zoom in and out on the document viewer and a document page"
status = "approved"
tasks = ["ATM-864"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T09:02:29Z
updated = 2026-12-02T16:36:06Z
+++

Zoom on the document viewer and a document's page: 50% to 200%.

## What changed
- **`lib/zoom.ts`:** the steps (50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200), in and out from any level (one between steps goes to the next step), clamping, the ⌘/Ctrl key map (`+`/`=`, `-`/`−`, `0`), and the level kept per viewer (`panel`, `page`) in the dashboard's prefs (`documentZoom`), which already survive refused storage.
- **The title bar:** − / the level / +, one bordered group; a click on the level resets it to 100%; − and + disabled at the limits. A `minus` icon joins `Icon.svelte`.
- **Keys:** ⌘+ / ⌘− / ⌘0 (Ctrl elsewhere) while the viewer is open and the focus is in it or nowhere in particular; never while typing in a field. They're taken from the browser, which would zoom the whole dashboard.
- **How it scales:** CSS `zoom` on the page's parts (`DocumentPage`'s `zoom` prop), so the text scales and reflows to the page's width. The chrome and the Markdown margin's numbers keep their size; they're placed from what was drawn, so they follow. A code file's gutter takes the zoomed line height; its numbers shrink only when the lines get too tight for them. This is separate from Settings' Text size and multiplies with it.

## Tests
- Unit: steps and limits, in and out from on and between steps, clamping bad values, per-viewer storage (including a stored `null` or a bad value), the key map.
- Component: buttons, keys, the reset, the limits, a focused field keeping its keys, and the level kept per viewer.
- e2e (Chromium and WebKit, `@webkit`): the text grows and reflows in the same width while the title keeps its size; the last line's number stays beside its text at 150% and 67%; a code file's gutter stays as tall as the code at 175%; the keys work; the level is kept after a reload; a document's page keeps its own level, apart from the window's.

One existing test changed: the window drag test now grabs the bar's title. The bar's middle can be a zoom button now, and buttons don't start a drag.

Functional e2e and the timed project pass. One WebKit review-page test failed once under the full suite's load; it passed 3 of 3 on its own.

## To check
How the − / % / + group looks in the bar, in a narrow window too; whether 67% (rather than 66%) reads right.
