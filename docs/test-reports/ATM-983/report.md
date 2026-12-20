# Test report: ATM-983, a rendered page is never squished

Tested on 2026-12-19 in Chromium and WebKit (Playwright) against this branch's build. A Markdown document with a long
paragraph was opened in the document viewer, and in a review's rendered view, Split and Unified. The window was then
narrowed step by step. The screenshots come from the e2e tests "a Markdown page is a sheet of paper" (documents.spec.ts)
and "Rendered: the page a sheet of paper" (reviews.spec.ts), which measure the same things.

## Results

| Check | Result |
|---|---|
| Document viewer, windows of 1600, 1100, 800, 600 and 400px: the page 980px wide, the paragraph's line count and height unchanged | ✅ |
| Document viewer, narrower than the page: the desk scrolls sideways to the page's edge | ✅ |
| Review, Split, windows of 2600, 1600, 1100 and 700px: each side's page 980px, the same line breaks; each side scrolls sideways | ✅ |
| Review, Unified, windows of 2600, 1100 and 700px: the same | ✅ |
| Zoom (ATM-978) still scales the fixed page; Fit width in the viewer fits it | ✅ (the zoom tests) |
| Print: the page takes the paper's width | ✅ (the print test) |
| The same in WebKit | ✅ |

## Screenshots

A review in Split on a wide window: the whole page on each side.

![Split, 2600px](review-split-2600.png)

The same at 1100px: each side's page keeps its width and line breaks, and each side scrolls sideways.

![Split, 1100px](review-split-1100.png)

At 700px:

![Split, 700px](review-split-700.png)

Unified at 700px:

![Unified, 700px](review-unified-700.png)

The document viewer at 600px and at 400px: the same page, cut by the window rather than squeezed.

![Viewer, 600px](viewer-600.png)

![Viewer, 400px](viewer-400.png)

## Seen, not part of this task

- At 400px the viewer's toolbar runs past the window's edge (the screenshot above). That predates this change.
- The task's test list asks for a screenshot baseline of a narrow window. The visual suite's baselines are made in
  Docker, which this work didn't run. The screenshots here stand in for it until a baseline is made.
