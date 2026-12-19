+++
id = "01a28e21-7fc4-70d1-a7bd-5f813bec898e"
number = 475
title = "Zoom in the diff viewer: the code’s text in the source view, the page whole when rendered"
status = "approved"
tasks = ["ATM-978"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T11:48:09Z
updated = 2026-12-19T18:27:57Z
+++

Zoom in the review page's diff viewer (ATM-978). The document viewer already had its zoom (ATM-864); this adds the diff viewer's.

## What to check

- **The bar's Zoom group** on the Diffs tab: − / level / +, the level resetting to 100% on a click; ⌘ or Ctrl with + − 0 while the Diffs tab is shown (not in a text box, not when the document viewer is open over the page, not on another tab).
- **Source view:** the code's text grows (`--diff-zoom` on `.review-diffs`, read by `DiffCode.svelte`: the code, the line numbers and the gutter scale with it), so the rows are measured from the larger text and nothing is drawn over anything.
- **Rendered view:** the page is drawn larger as a whole, laid out as at 100% (as a PDF zooms, as the document viewer does): `RenderedSide.svelte` wraps the page in a frame sized to the scaled page, `transform: scale()` inside it, and the side scrolls sideways when wider. The pointer's lines, the + and the comment balloons are measured in the page's own units (divided by the scale).
- **A level per view** (`diff-source`, `diff-rendered` in `lib/zoom.ts`'s `documentZoom` preference), kept for the next page.

## Tests

- Unit: `zoom.test.ts`, the two diff levels kept apart from each other and from the document viewer's.
- e2e: `reviews.spec.ts` "zoom: …", in Chromium and WebKit: keys and buttons, the code's text size and row height, the page scaled 1.5× with its numbers level with their text, a comment picked on the zoomed page landing on its line, the keys left to a text box and off the Diffs tab, both levels kept across a reload.
- Report with screenshots: `docs/test-reports/ATM-978/report.md`.

## A question for you

At 150% the comment balloons in the rendered view's margin are drawn at 150% too, as part of the page, so a balloon's buttons can be past the card's edge until the side is scrolled (screenshot 04). Should the balloons stay at 100% beside a zoomed page instead?

## Also

`help.spec.ts`'s off-page links test read the topic list before it was drawn; under load it found none and failed. It now waits for the list.

## Left out

**Pinch to zoom** is left out: Chromium sends it as ctrl+wheel, Safari as gesture events, and WebKitGTK and WebView2 in the app each differ again. Checking it in the Windows app needs the VM. It would be a task of its own if wanted. ATM-1141 places the zoom control on the new review page's bar (design §8).
