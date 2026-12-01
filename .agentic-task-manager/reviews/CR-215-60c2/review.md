+++
id = "01a2306c-8719-768c-be32-c1863ef860c2"
number = 215
title = "Sidebar rows drag with the pointer (CR-214 c1)"
status = "approved"
tasks = ["ATM-807"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T07:05:48Z
updated = 2026-12-01T07:09:23Z
+++

The fix for CR-214's comment c1 (dragging did not work in the app, and showed a + cursor while dragging).

- **Why it failed:** the rows used HTML5 drag and drop. WebKit, the app's webview, never starts HTML5 drag and drop from a button (the row's tab is one), and the window's own drop handling showed the copy cursor, the +. The strip's tabs hit the same wall in T-532 and drag with the pointer.
- **Now:** the sidebar's rows drag with the pointer too. A press past 5 px starts the drag, and it follows the pointer on the window until let go, so a drop on Pinned's free space or out of the sidebar is seen. A line shows where the row lands: before or after a row, by which half of it you are over, or at a section's end. The row dims, the cursor is a grabbing hand, and the click after a drop doesn't select. Let go outside the sections, nothing moves.

**Tests:** the component test drives pointer events (within a section, into Pinned, back to Open; a press under the threshold is a click; let go outside, nothing moves). The drag e2e now also runs in WebKit. `pnpm run check`, the unit tests (2262) and the full functional e2e (677, WebKit included) pass.
