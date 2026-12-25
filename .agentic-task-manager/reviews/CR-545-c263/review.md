+++
format = 2
id = "01a2aec0-fb0d-7567-ad9c-1dd7fbe0c263"
number = 545
title = "Shortcuts 4: one list of the keys, on ? and in Help"
status = "approved"
covers = ["ATM-1322"]
author = "claude:1e915263"
reviewers = []
baseline = "311e83f3376508e6611ba92834612322dac0a6ee"
created = 2026-12-25T19:50:12Z
updated = 2026-12-25T20:15:50Z
+++

Shortcuts 4 (docs/keyboard-shortcuts-design.md §3.6): one list of the keys, on ? and in Help.

## What it does

- **`?`, anywhere a box you type in doesn't have the focus,** opens Keys. It ignores ⌘, Ctrl, Alt and a key held down.
  - **First part, in the app ("In the app"):**
    - The page's own numbered keys: ⌘1–⌘8 and ⌘9, Hold ⌘, ⌥⌘1–⌥⌘9, Hold ⌥⌘.
    - Then every menu item that has a key, in menu order. They come from the app's live menu definition (`menu` command), as written on this platform, with the trailing "…" dropped. On Windows and Linux they include Ctrl+F4 and Ctrl+PageDown/PageUp. A project's View tabs are left out; one row says them.
    - Then q and ?.
  - **First part, in a browser ("On every page"):** the tabs' keys, q and ?.
  - **Second part, on a code review:** the review page's own keys. This is the list `?` used to show there, minus q and ?, which are in the first part now.
- **The review page no longer owns `?`.** Its `ReviewKeys` dialog is gone, and the one Keys dialog lives in the root layout.
- **Help:** "The sidebar and tabs in the app" gets a **Keys** section: a short note on Windows, Linux and the browser, the Mac table, and the code review table.

## Keeping Help in step

- **Rust, `menu/tests.rs`, `helps_keys_table_lists_every_shortcut_of_the_mac_menus`:** builds the Mac menus and requires a `| ⇧⌘T | Reopen Closed Tab |` row in docs/help.md for every item with a key. A menu key added, changed or renamed fails until Help says it.
- **Dashboard check, `tests/checks/help-keys.test.ts`:** requires Help's first table to have the page's own rows (`ownKeys(true, true)`, q, ?), and its review table to have `pageKeys(true)`.
- Both read the same sources the dialog shows: the menu definition, `ownKeys`/`everywhereKeys`, and `pageKeys`.

## Code

- `lib/app-keys.ts` (new):
  - `isKeysKey`.
  - `menuKeys(menus, mac)`.
  - `ownKeys(mac, inApp)`, `everywhereKeys()` and `appKeys`.
- `lib/api/menu.ts`: `shortcutLabel(accelerator, mac)` now writes a Mac's symbols too, in the Mac's order (⌃⌥⇧⌘).
- `lib/dialogs/KeysDialog.svelte` (new): the two parts. In the app it asks the app for its menus when opened.
- `+layout.svelte`: the `?` key, and the dialog with the review part when a review is shown.
- `lib/reviews/keys.ts`: `?` is no longer a Diffs key; `pageKeys` lists only the review's own.
- Deleted: `ReviewKeys.svelte` and the review page's `keysOpen`.

## Tests

- **Unit:**
  - `app-keys.test.ts`: what opens it and what doesn't; menu rows per platform with aliases, view items, submenus and "…"; app and browser parts.
  - `api-menu.test.ts`: Mac labels.
  - `review-keys.test.ts`: `?` is no longer a Diffs key.
- **Component, `KeysDialog.component.test.ts`:** app part from the asked menus; review part with its heading; browser asks nothing; closed shows and asks nothing; Close.
- **e2e:**
  - `app.spec.ts`: in the app, `?` lists the own keys, Close Tab from the menu, and This list last; Escape closes; `?` in the search box is text. In a browser, four rows under "On every page".
  - `reviews.spec.ts`: the review's part (8 rows, Ctrl+Alt+B) and the app's part.

## Two test fixes along the way

- The e2e fixture's menu now gives Reload its key (CmdOrCtrl+R, as the app's menu has it), so the Keys test can see a menu row.
- `reviews.spec.ts` (ATM-606): the Code Reviews tab's name now ends with its key, `, Ctrl+Shift+N`. This came from ATM-1321 (CR-544), whose e2e run missed this spec.

## To look at

- The two headings ("In the app" or "On every page", then "On a code review").
- Help's table is the Mac's. The note says Windows and Linux use Ctrl and Ctrl+Shift, and the menus there show their keys.
