+++
id = "01a28e30-47c6-736f-8205-5c2199a4277c"
number = 476
title = "A Markdown page is a sheet of paper: a fixed width, scrolled sideways when the window or side is narrower"
status = "approved"
tasks = ["ATM-983"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T12:04:18Z
updated = 2026-12-19T18:28:17Z
+++

A rendered page is never squished (ATM-983, from ATM-IN-42). A Markdown document's page is a sheet of paper of a fixed width, in the document viewer and in the review's rendered view, split or unified. A narrower window or side scrolls it sideways rather than shrinking it and breaking its lines elsewhere.

## What to check

- **`app.css`:** `.doc-page[data-kind='markdown']` has `width: var(--doc-paper-width)` (820px, the old maximum; a document style sets its own, GitHub's 980px, in `themes/doc-styles.css`). Before, it had only `max-width` and shrank. Other kinds (code, text) keep a maximum: their lines don't wrap, and their block scrolls already.
- The narrow viewer's smaller page padding no longer applies to a Markdown page, since that padding reflowed it.
- **Print:** the page is the paper's width again (`[data-print-root] .doc-page`), as before.
- **`DocumentViewer.svelte`:** the zoom's page width at 100% is the Markdown page's own width, so Fit width scales the fixed page.
- **`RenderedSide.svelte`:** the page and its comments' margin are a row at their own width (`max-content`), centered in a wider side and at its left in a narrower one. The side scrolls sideways (`overflow-x: auto`, at any zoom). The zoom measures the row itself, not the side's room.
- A design consequence: in Split at a usual window width each side is narrower than the page, so each side scrolls sideways on its own. That is what the task asks for ("in split view"). Unified or a wider window shows the whole page.

## Tests

- e2e, Chromium and WebKit:
  - `documents.spec.ts`: "a Markdown page is a sheet of paper". At window widths of 1600, 1100, 800, 600 and 400px, the page is 980px, the paragraph's line count and height are unchanged, the desk scrolls sideways, and the page's edge is reached by scrolling.
  - `reviews.spec.ts`: "Rendered: the page a sheet of paper". The same checks for Split and Unified, down to 700px, with each side scrolling.
- Existing tests changed with the behavior:
  - ATM-592's width check in `reviews.spec.ts` now expects 980px whatever the room, where it expected the page to shrink with it.
  - "a viewer too narrow for its words" now checks that the desk scrolls, not the table (the page no longer narrows, so the table fits it).
- Two tests press where things show, with the mouse, rather than with Playwright's `click()` or `hover()`. Those first scroll their target into view, and a fold or a page wider than its side scrolled the side sideways, which a person's click doesn't do: the drag over two blocks, and the contents box in the viewer's corner.

## A consequence to look at

The viewer's contents box (top left) and find bar (top right) are sticky to the top only. When a page wider than the viewer is scrolled sideways, they scroll with it. A sticky block can't move outside its containing block, the desk's content box. Holding them in the corner would take the desk's content as a box as wide as the page. I left that out; say if you want it.
- Report with screenshots of a narrow window: `docs/test-reports/ATM-983/report.md`. There is no new screenshot baseline: the visual suite's baselines are made in Docker, which needs your go-ahead.
