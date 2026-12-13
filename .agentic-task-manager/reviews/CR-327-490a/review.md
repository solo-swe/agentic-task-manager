+++
id = "01a265aa-397a-7135-92e8-d6ea08ba490a"
number = 327
title = "Check for Updates always answers, and offers a version put off when asked"
status = "approved"
tasks = ["ATM-908"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:13:04Z
updated = 2026-12-11T22:37:08Z
+++

The atm app 0.46.0 didn't show 0.48.0, and its Check for Updates did nothing at all.

## Why

- The check doesn't read Homebrew's formula. It reads the latest GitHub release's `latest.json`, and 0.48.0's is correct: version 0.48.0, darwin-aarch64 and darwin-x86_64, signed.
- What hid the release was the page:
  - A version put off with Not now (the ×) was never offered again, even by the menu's forced check (`state.test.ts` asserted exactly that). It's kept in prefs, so a restart didn't help.
  - Up to date and a failed check both answered null, and a forced check said nothing either way.
- I can't tell from here which of the two the user hit. Both are fixed.

## What to check

**`updates.rs`**
- `ReleaseStatus` is what `check_update` answers:
  - `available`, with the update
  - `up_to_date`, with the running version
  - `not_updatable`, for a debug build
- `status_of` decides it from what the updater found. A latest release whose version isn't a release's, or a running version that isn't, is an error: the check shouldn't offer what `installable` would refuse.

**`updates/check.rs`** is the adapter. It maps the updater's error to "the latest release couldn’t be read: …".

**The page**
- `checkAppUpdate` answers `ReleaseStatus`, or `unknown` with the error.
- The state:
  - Asked for from the menu, the check offers even a version put off. Otherwise it sets `updateAnswer` (up to date, not updatable, or why it failed), which stays until closed.
  - On its own, it answers nothing. Up to date drops an offer, a failed check keeps it, and a version put off stays put off.
- `UpdateNotice` shows the answer on the update line, with Close.

## Tests

- Rust: available (newer, `v` prefix), up to date (none found, the same version, an older one), malformed versions on either side, and the tags.
- Unit:
  - the client's answers and failures
  - the state: each case forced and unforced, put off, and closed
- e2e: the menu's check after Not now and a reload offers it again, then up to date, Close, then a failed check.
