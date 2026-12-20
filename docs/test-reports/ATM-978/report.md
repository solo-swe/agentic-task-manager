# Test report: ATM-978, zoom in the diff viewer

Tested on 2026-12-19 in Chromium and WebKit (Playwright) against this branch's build, on the e2e fixture's review CR-2
with a changed Markdown file (`docs/plan.md`). The screenshots come from the e2e test "zoom: the code’s text in the
source view, the page whole in the rendered view; keys and buttons, a level per view", which checks the same things by
measurement.

## Results

| Check | Result |
|---|---|
| The bar's Zoom group: −, the level (a click resets it to 100%), + | ✅ |
| ⌘ or Ctrl with + − 0 on the Diffs tab | ✅ |
| Source view: the code's text 1.25× at 125%, the rows taller with it | ✅ |
| Rendered view: its own level; the page 1.5× at 150%, laid out as at 100%, the side scrolling sideways | ✅ |
| Rendered view at 150%: line 1's number level with the heading; the + on the heading opens the comment on line 1 | ✅ |
| In the comment box, ⌘ = is the box's, not the zoom's | ✅ |
| Off the Diffs tab, the keys aren't the review's | ✅ |
| Both levels kept across a reload | ✅ |
| The same in WebKit (the app's engine on macOS) | ✅ |

## Screenshots

The source view at 100%:

![Source at 100%](01-source-100.png)

The source view at 125%: the code's text and its numbers larger, the bar saying 125%:

![Source at 125%](02-source-125.png)

The rendered view at 100% (its own level):

![Rendered at 100%](03-rendered-100.png)

The rendered view at 150%, a comment opened from the heading's +: the page drawn larger as a whole, its numbers
beside their text:

![Rendered at 150%, a comment opened](04-rendered-150-comment.png)

## For the reviewer

- At 150% the comment balloon in the margin is drawn at 150% too, as part of the page. Its buttons are reached by
  scrolling the side sideways. Keeping the balloons at 100% beside a zoomed page is possible, if you prefer it.
- Pinch to zoom is left out (see the review's summary).
