# The review's diffs pane on one canvas: the prototype and what it showed (ATM-1492)

The code review's middle pane, every file's diff, drawn on one canvas from a model of its own, behind the review
layout's `canvas` flag (`atm-review-layout` in local storage). Its purpose: to decide, on evidence, how the pane keeps
its place, after ATM-1489 and ATM-1490 showed that correcting the browser's scroll after it lays out keeps failing.

## The model

Five small modules, none of which knows about the canvas, each unit-tested:

| Module | What it is |
|---|---|
| `pane-items.ts` | The pane's items in order: each file's head, its rows and folds (one item for its lines until its text comes), a gap. Every item has an ID that stays through every change. |
| `pane-metrics.ts` | Each item's height from fixed metrics: a line is 20 px, a long line wraps at the pane's width in columns of a monospace font measured once. |
| `pane-viewport.ts` | Where the pane is: one item and its distance from the pane's top. Everything on screen is worked out from that. A height that changes moves only what is on the far side of the item from the place. A scroll moves the place, then names the item now at the top. |
| `pane-pick.ts` | Lines picked by press and drag, by row IDs, and the lines and side they name for a comment. |
| `pane-fling.ts` | A touch fling's speed on release and how it slows. |

The canvas component (`CanvasPane.svelte`) draws what the viewport says is visible, with the themes' colors, and
turns input into the model's calls. Nothing it does reads back a layout.

## The cases

Every case in Chromium and WebKit (`tests/e2e/canvas-pane.spec.ts`; the rare ones at 1,000 runs, 16 workers in WebKit):

| Case | Result |
|---|---|
| + on a wrapped line: the pane stays, the sidebar opening and narrowing the pane | held, 1,000 of 1,000 in WebKit (the DOM pane: thrown about 2 in 1,200 at best) |
| A second pick below and above a scrolled one moves nothing (ATM-1489's) | held, 1,000 of 1,000 in WebKit |
| 94 files scrolled to the end and back by the wheel, every frame checked: never a step back | held; frames median 16.7 ms and worst 17.5 ms in Chromium, median 16.0 ms and worst 21 ms in WebKit |
| The same by the keys, End and Home | held |
| A jump between files from the tree: the head at the top, the 30 files coming above it moving it not | held |
| A press picks the row drawn under the pointer, even just after a wheel and before the next frame | held |
| A fold above the line read opens upward, the line read staying | held |
| Lines picked by a drag past the pane's edge: it scrolls on, the pick stopping at its file's last line | held |
| A touch flick scrolls on after the finger lifts and slows to a stop; a tap picks a row | held in Chromium; WebKit's touches can't be driven by Playwright, and the macOS app gets a trackpad's scroll as wheel events |
| Unified and Final, wrapping on and off | built; Final has no folds |
| Lines don't move when highlighted | not built (below); the heights come from the metrics alone, so a color can't change them |

One bug came up and was fixed on the way: a press on the sticky file head picked the row hidden under it.

## What the canvas gives up

What the browser does for text in the DOM, the canvas must do itself:

- **Selecting and copying text**: only lines picked for a comment exist; no native selection, no copy.
- **Find in page**: the browser's find doesn't see a canvas.
- **Accessibility**: a screen reader sees one image. A hidden DOM mirror of the visible lines would be needed.
- **Highlighting**: CompMD gives a rendered tree, not tokens. A canvas needs colored runs, from walking CompMD's
  code spans or from a highlighter giving tokens (a new dependency).
- **The rendered Markdown side**: tables, diagrams and math can't be drawn by our code. They would stay DOM, laid over
  the canvas at the model's places, with measured heights.
- **Threads in the diff, split view, search marks**: each drawn and hit-tested by hand.

## Size

| | Lines |
|---|---|
| The prototype: the model | 350 (`pane-items`, `pane-metrics`, `pane-viewport`, `pane-pick`, `pane-fling`) |
| The prototype: drawing and input | 700 (`pane-draw`, `CanvasPane`) |
| Its tests | 830 (unit 510, e2e 320) |
| The DOM pane it would replace | 3,030 (`DiffView`, `DiffCode`, `ReviewFile`, `RenderedSide`, `LineMarks`, `pane-anchor`) |

## Recommendation

What held every case was the model, not the canvas. The place as an item and its top, heights known from the items,
a scroll naming the item at the top: no layout is read back and nothing is guessed from timing, so nothing can move
on its own.

**Keep the model and draw it in the DOM**: a pane of absolutely placed rows, only the visible ones with a margin,
each at the top the viewport gives it. The code keeps its fixed metrics: every row is one visual line that our own
wrapping cut, so the browser never wraps and its heights are ours. Rendered Markdown blocks are measured once and
given to the viewport with `setHeight`, which moves only what is beyond them. The browser's text selection, copy,
accessibility and CompMD's highlighting stay. Find in page sees only the rows in the DOM; a review's own find, over
the model, covers the rest.

Its cost, in tasks:
1. A DOM renderer of the visible items on the model (heads, rows, folds, tints, gutter, sticky head), in place of
   `pane-draw`, with the e2e cases above carried over.
2. Threads and comment boxes as items with heights, and the marks beside line numbers.
3. Split view as items of two columns.
4. The rendered side: its blocks as items with measured heights.
5. The switch: the new pane the default, `pane-anchor.ts` and the provisional measuring removed (about 3,000 lines
   out, 1,200 to 1,500 in).

About one sprint. **The canvas itself** is worth it only if the DOM renderer can't hold 60 frames a second on the
long review, which the canvas does with room to spare; its list of features to rebuild is longer than the DOM
pane's whole cost.
