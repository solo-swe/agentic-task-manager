+++
id = "01a237a1-5dde-74be-ac39-f29fdd1566c8"
number = 252
title = "Document zoom as a print layout: the page scaled whole, Fit width, Fit page and pan"
status = "approved"
tasks = ["ATM-864"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T16:40:51Z
updated = 2026-12-02T16:47:41Z
+++

The document zoom as a print layout zooms: the page as a whole, with Fit width, Fit page and pan (CR-250's comment and the plan in its reply).

## What changed
- **The page scales as a whole.** It is laid out at its width at 100% and drawn larger or smaller with a transform, in a frame of the size it is drawn at, so its lines break where they do at 100%. At 100% the frame and the paper take no part in the layout (`display: contents`), so nothing moves there.
  - **Centered or scrolled:** narrower than the viewer, the page is centered; wider or taller, the body scrolls both ways.
  - **Pan:** a drag on the desk around the page pans it (a grab cursor there). A drag on the page still selects text.
- **Fit width and Fit page**, after +:
  - **Fit width:** the page's width fills the viewer's.
  - **Fit page:** the whole page shows. A long document, whose whole page would be under 50%, fits its width instead.
  - **Following the viewer:** a fit follows as the viewer resizes, until a level is chosen (−, +, the level, ⌘0). Pressed again, a fit lets go and keeps the level it had.
  - **Kept per viewer** (`documentZoomFit`), like the level.
- **The margin and the marks stay in the page's own coordinates:**
  - `DocumentPage` divides what it measures on the screen by the zoom: CompMD's line boxes (`getBoundingClientRect`, so scaled), its parts' places, and the pointer over the margin. It does so once, when measured, so a zoom changed later needs no new measuring.
  - For a code file, the viewer measures the gutter's top the same way, and the line height is the text's own again.
  - The two scrolls to `#L<n>` take the page's drawn top and scale the line's place.
- **Icons:** `move-horizontal` (Fit width) and `scan` (Fit page), from Lucide.

## Tests
- **Unit:** `fitZoom` for each case (each fit, at and past the limits, a long document, nothing measured yet), the fit kept per viewer.
- **Component:** the fit buttons, a level letting go of a fit, the fit kept per viewer.
- **e2e (`documents.spec.ts`, `@webkit`):**
  - at 150%, the paragraph is 1.5× larger both ways (no reflow), the title keeps its size, the last number sits beside its text, and the body scrolls sideways;
  - at 67% and 50%, the numbers stay beside their text; at 175%, a code file's gutter stays beside its code;
  - Fit width fills the room; Fit page shows the whole page; the fit is kept after a reload and followed on a resize; ⌘0 lets go of it;
  - at 200%, a drag on the desk pans.
- **Checks:** the check, 2504 unit tests, the documents and review specs in both engines, and the full functional e2e (728) pass.

## To check
- How it feels in the app: zoom in on a long Markdown document and pan.
- Should Fit page, for a long document, fit the width (as now) or the first screenful?
- Should a fit be the default when a document opens?
