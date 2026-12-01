+++
id = "01a23347-2b7c-7680-a16c-d6167f56c598"
number = 234
title = "The New Tab page fits the window, with the status bar"
status = "approved"
tasks = ["ATM-835"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T20:23:51Z
updated = 2026-12-01T20:27:39Z
+++

The New Tab page fits the window, with the status bar under it, as every other page.

## The cause
This dates from ATM-755, not this sprint:
- `App.svelte` drew the New Tab page without the `Footer`.
- Its main area had `min-height: calc(100vh - 40px)`, on top of the body's padding and, tab-focused, the content's top room. So it was always taller than the window, which is where the scrollbar came from.

## The fix
- The New Tab page's main area is `app-main`, as every page's: it takes the rest of the window.
- The status bar is drawn under it.
- The page's own `min-height` rule is gone.

## Checks
- Check and the unit tests.
- New in `app.spec.ts`, in both layouts: the status bar sits at the window's bottom and the page doesn't scroll.
- The full e2e suite runs in the release's verify.
