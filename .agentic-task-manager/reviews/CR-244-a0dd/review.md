+++
id = "01a235bb-2298-7186-8263-46d2f02aa0dd"
number = 244
title = "Submit review: a refresh no longer empties the summary; the closing not reproduced"
status = "approved"
tasks = ["ATM-863"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T07:49:46Z
updated = 2026-12-02T16:34:24Z
+++

Round 2: the Submit review form (and Poke's) is drawn out of the title bar, as a Bits UI popover.

## What you saw
The chevron said open, but nothing was drawn. The page's state was right; the drawing was not. Tab-focused, the review's title row is moved into the app's title bar, and the form was drawn inside that bar: `position: absolute` under its button, in a sticky header whose part clips sideways (`overflow-x: clip`) and is a container. The app's WebKit drew none of it there. Playwright's WebKit and Chromium draw it, which is why round 1 couldn't reproduce it.

## The fix
- **The forms are Bits UI popovers** (`Popover.Portal` and `Popover.Content`), as the project's rule for popovers has it (T-431). They are drawn at the page's top level, under their button and aligned to its right edge, above the title bar (z-index 60 over its 50).
  - They stay until used or canceled, or closed by Escape or a click outside, which is what ATM-863 asked for.
  - Focus isn't trapped and scrolling isn't locked; the summary box still takes the focus when the form opens.
  - The same in every layout and in the browser.
- **The bar's mouse-down** (`onBarMouseDown`) drags the window only from inside the bar's own band. Before, a press on the form's heading or padding started a native window drag, which on macOS takes the mouse-up from the page.

## Tests
- **Unit:** a press below the bar's band never drags (`shell.test.ts`). The form is drawn outside the page's bar and closes on Escape (`ReviewPage.component.test.ts`); two tests now find the form at the page's top level.
- **e2e (`app.spec.ts`, `@webkit`):** the form isn't inside `#app-titlebar`. It sits under its button at its right edge, is drawn where it is (a hit test), and a press on its heading drags no window. A click outside closes it.
- **Checks:** the check, 2490 unit tests and the full functional e2e (724) pass.

## To check
In the app, tab-focused, on a review with an open comment: the chevron opens the form and it stays. Try Poke too.
