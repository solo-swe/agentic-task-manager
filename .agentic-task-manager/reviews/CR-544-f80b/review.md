+++
format = 2
id = "01a2aeb7-b859-7679-88b7-11e6f8acf80b"
number = 544
title = "Shortcuts 3: the numbers shown while Cmd or Ctrl is held"
status = "approved"
covers = ["ATM-1321"]
author = "claude:1e915263"
reviewers = []
baseline = "4bab1884383a3058f7d1de1f66e033ee72409622"
created = 2026-12-25T19:40:05Z
updated = 2026-12-25T20:15:34Z
+++

Shortcuts 3 (docs/keyboard-shortcuts-design.md §3.5 and §3.7): the numbers shown while ⌘ or Ctrl is held.

## What it does

- **Holding ⌘ (Ctrl on Windows and Linux) alone for 400 ms** shows each sidebar entry's number at the row's end, where the waiting mark is. The mark makes room for it and comes back on release, and its "N waiting for you" stays for a screen reader. On the collapsed rail the number sits over each icon, in the dot's place. The first eight entries carry 1 to 8, and the last one past them carries 9.
- **Holding ⌥⌘ (Ctrl+Shift)** shows the tab bar's numbers instead, its first nine tabs in their order.
- **The numbers go** when a key is released, when another key is pressed (⌘C, Ctrl+1), when the window loses focus, or when the page is hidden. Alt alone never shows them.
- **Accessible names carry the key** always, not only while it is held:
  - Sidebar rows: `aria-labelledby` names the label and a hidden key span, so "Beta, Ctrl+2".
  - Rail and tab bar: `aria-label` ends with ", Ctrl+2" or ", ⌥⌘2".
  - The numbers themselves are `aria-hidden`.
- **Reduced motion:** the numbers fade in over 120 ms, and with reduced motion they appear without a fade.
- **In a browser,** only ⌥⌘ (Ctrl+Shift) shows anything, and the page now handles **⌥⌘1–9 (Ctrl+Shift+1–9)** itself to select the project's tab. §3.7 says the page has those keys in a browser, but until now only the app's menu did, so the hint would have numbered keys that did nothing.

## Code

- `dashboard/src/lib/held-keys.ts` (new) holds the key logic:
  - `hintOf`: which numbers a modifier asks for, per platform.
  - `tabNumberOf`: ⌥⌘N or Ctrl+Shift+N, read by `code`, since Shift changes the character.
  - The key labels and `tabKeys`.
  - `watchHeldKeys`: the 400 ms timer and what cancels it, over any `EventTarget`.
- `held-hints.svelte.ts` (new) is the shared state: what is shown, and whether this is a Mac (from the user agent).
- `tab-rows.ts` gains `entryNumbers(sections)` beside `numberedEntry`, so the hint and ⌘N share one ordering.
- `+layout.svelte` starts the watcher: entries and tabs in the app, tabs only in a browser. It also handles the browser's tab keys.
- `Sidebar.svelte`:
  - New snippets: `keyName`, `endMark` and `railMark`.
  - `nameSources` builds the rows' `aria-labelledby`.
- `ViewTabs.svelte` takes `keys` and `keysShown`; `ViewPanel.svelte` passes the project tab bar's.
- `app.css` styles `.view-tab-key`.
- Help: both key paragraphs mention holding the keys.

## Tests

- **Unit, `held-keys.test.ts`:**
  - Platform detection.
  - `hintOf` and `tabNumberOf` over every modifier mix on each platform.
  - The timer: nothing before 400 ms; a repeat doesn't restart it.
  - Each cancel, before and after the numbers show: another key, release, blur, page hidden.
  - ⌥ added at once once shown, or after the delay before then.
  - Browser targets, Windows/Linux keys, and stopping the watcher.
- **Unit, `tab-rows.test.ts`:** `entryNumbers` for none, one, few, eight and many entries.
- **Component, `Sidebar.component.test.ts`:**
  - The numbers in rows and on the rail.
  - The mark making room, with its screen-reader text kept.
  - Each entry's key in its name.
  - The existing name checks now include the key.
- **Component, `ViewTabs.component.test.ts`:** keys in names; numbers only while held, in the badge's place.
- **e2e, `app.spec.ts`:**
  - In the app: Ctrl held, then Ctrl+Shift, then release; Ctrl then C, and Alt alone, show nothing.
  - In a browser: Ctrl shows nothing; Ctrl+Shift shows the tab numbers, and Ctrl+Shift+3 goes to Dependencies.
- **Screenshots, `visual.spec.ts`, tagged @webkit:** the sidebar, the rail and the tab bar with numbers. Their Linux baselines are made in the release task with the rest.

## To look at

- The numbers' look: a small bordered chip, in the badge's cell on rows and centered over the icon on the rail.
- Whether the always-on key in each name is too chatty for a screen reader. The design asks for it.
