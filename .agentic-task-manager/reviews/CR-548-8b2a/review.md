+++
format = 2
id = "01a2af1b-0d50-7678-a728-f66465e88b2a"
number = 548
title = "Shortcuts 6a: the keys kept in the customization, the menus built from them"
status = "approved"
covers = ["ATM-1324"]
author = "claude:1e915263"
reviewers = []
baseline = "0625d1d0c8f0788cb7859667c43cd68047cfbd2e"
created = 2026-12-25T21:28:35Z
updated = 2026-12-25T21:42:42Z
+++

Shortcuts 6a (docs/keyboard-shortcuts-design.md §3.8, first of three, split with you): the keys kept in the customization, and the menus built from them. Nothing in the UI changes yet: 6b makes the page's own keys read them, and 6c is Settings ▸ Keys.

## What it does

- **One source for the default keys:** `crates/atm-common/schema/shortcuts.json` lists every action that has a key, with its Mac and Windows/Linux default:
  - the menus' items: `close_tab`, `reopen_closed_tab`, `toggle_sidebar`, …;
  - the numbers' modifier pairs: `sidebar_entries` (⌘ or Ctrl) and `project_tabs` (⌥⌘, or Ctrl+Shift);
  - the pages' own keys: `show_keys` (?), `add_to_inbox` (q), and a review's n, p, c, Shift+C, ], [, v, find and sidebars.
  The app's menu now takes its accelerators from it instead of literals. Quit stays out of the list: its key differs between Windows and Linux, and the system takes ⌘Q anyway.
- **atm-common `shortcuts`:**
  - `ShortcutAction` and `KeyCombo` are newtypes. A combo is modifiers (CmdOrCtrl, Ctrl, Alt, Shift, Super), each once, then a key (A–Z, Digit0–9, F1–F24, named keys), or modifiers alone for the numbers.
  - `PlatformFamily` is `mac` or `others`.
  - `ShortcutChoice { action, platform, key: Option }`; `key: null` means taken away.
  - `check_shortcuts` refuses an action without a key, an action twice for one family, or a key of the wrong kind.
  - `kept_shortcuts` reads leniently, and `shortcut_in_force` gives the choice or else the default.
- **The customization:**
  - `Customization.keys` holds only the changed keys. It is optional in JSON, so a page from before sends none.
  - The config record keeps them as `keys.N`, with `.platform` and `.key`; no `.key` means taken away, and an entry whose key isn't one is left out.
  - `check` applies `check_shortcuts`.
  - Settings ▸ View's resets keep the keys.
- **The menus:**
  - The page reports this platform family's changed keys in `MenuState.keys`, read leniently.
  - Each item takes the key in force.
  - The View menu's tab keys are the `project_tabs` pair plus the digit.

- **API 5.3:** `Customization.keys` and `MenuState.keys` are new optional fields, so the change API moves a minor version, with the types' fingerprint.
- **Not in this part:** the defaults' TypeScript, generated from `shortcuts.json` by `dashboard/build/generate.ts`. 6b, the first to read them, adds it.

## Tests

- **Rust:**
  - `shortcuts`: names and combos, good and bad; every default of its kind and listed once; the key in force; the check; the families.
  - `customization`: written and read back, a taken-away key without `.key`, lenient reading of every kind of bad entry, refusals changing nothing, a page sending no `keys`.
  - `menu`: changed keys on their own family only, taken away, the tabs following their pair; reported keys read leniently. The existing menu tests pass unchanged, so the defaults are the same keys as before.
- **Dashboard:**
  - `readCustomization` reads keys leniently.
  - `keysOn` gives the family's keys.
  - `menuStateOf` reports them.
