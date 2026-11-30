+++
id = "01a229da-4a4f-71c5-94e1-29bd711a1e33"
number = 193
title = "ATM-789: the details’ × is a 32px target holding its glyph"
status = "approved"
tasks = ["ATM-789"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T00:28:21Z
updated = 2026-11-30T22:41:41Z
+++

IN-8: the details' × sometimes didn't respond. The pointer didn't change and clicks did nothing until the mouse moved around it.

**Reproducing.** I couldn't reproduce anything lying over the button. A test checks, every frame, the element at the ×'s middle: for half a second as the panel opens and after a wheel scroll, in Chromium and WebKit. It's always the button. A second test scrolls the wheel over a Mermaid diagram's frame and goes straight to the ×; the click lands every time (5 of 5 in each engine).

**What I did find.** The button was 14 × 24 px, while the × it draws is 27–28 px tall. Part of the visible glyph was outside the button, and the target was below the 24 px minimum target size (WCAG 2.5.8). Hovering the × didn't always hover the button, so the pointer didn't change and the click missed until the pointer found it. That fits the report, but please say whether it matches what you saw. **If it happened somewhere else (in the app, over a particular task), send it back with where, and I'll look again.**

**The fix** (`app.css`, `.detail-head .detail-close`): a 32 px square (`--space-10`) with the glyph centred in it, pulled up and out by what it grew so the × stays where it was, and a hover background that shows the target.

**Tests** (`detail.spec.ts`, both `@webkit` so they run in WebKit too):
- nothing covers the × as the panel opens or after a scroll;
- the button is at least 32 px square and holds the whole glyph;
- a real mouse click at its middle closes the panel, right after opening and after a wheel scroll;
- the click also lands after the wheel scrolled over a diagram's frame.

The panel's screenshots will change where they show the × (its hover and size); they're regenerated in the release task.

Checked: `pnpm run check`, the unit tests, and the full functional e2e (650 passed).
