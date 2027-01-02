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
| A wrapped long line takes as many rows as it fills: a press on its second row picks it, unwrapped the next line | held |
| Opened at a file's address (`?file=`) | held |
| The place through a switch between Unified and Final, each kind of item at the top (a line, a removed line, a fold, a file not come yet, a head, a gap), and a file's rows going and coming back | held in the model's unit tests, not driven through the page's Layout menu |
| Lines with emoji, Chinese, Japanese or Korean, or accents written as their own character, wrapped: as tall as the rows drawn | held in the unit tests: one function cuts a line, between graphemes at their measured widths, for its height and its drawing |
| Lines don't move when highlighted | held: the heights come from the metrics alone, so a color can't change them |

Fixed on the way: a press on the sticky file head picked the row hidden under it; switching the layout with a removed
line or a fold at the top threw the pane to another file (the place went by index); wide characters were counted as
one column; another round of the review kept the earlier round's texts.

**Not built:** highlighting, zoom, the keys between changes and between files, rendered Markdown, split view, threads
in the diff.

## Nothing given up: each part built on the canvas

Each part the canvas would give up, built with our own code on the same model, one at a time. What counts as it
holding is set before it is built.

| Part | What counts as holding | Result |
|---|---|---|
| Text: select by dragging on it, copy (Ctrl+C, the menu's Copy) | the copy equals the files' text: a wrapped line stays one line, tabs kept, a selection over two files leaves their heads out, a drag past the edge over more than two screens copies from where it began; Escape clears it | held in both engines. A press on the line numbers picks lines for a comment, a press on the text selects text, as today's pane. One function cuts a line, so a press, a selection and the height read the same cuts |
| The rendered Markdown side | a picture finishing above the line read, while scrolling up, moves the line read not; every frame scrolled moves the line at the middle by exactly the scroll | held: 300 of 300 in WebKit at 16 workers, and in Chromium. Each top-level block is an item, drawn as DOM laid over the canvas at the model's places, its height estimated from its lines until measured. The model needed one more rule: the place's own item, partly above the pane, grows upward |
| Find | the same matches and count as today's find, folded lines and files not loaded yet included | held in both engines. It searches the model, not what is drawn: a line matches as today's find matches (case ignored, any run of whitespace for a space), in every row, in the lines folded (from the file's text) and in a file not come yet (from its patch). Today's find counts only the lines its pane has drawn and names the other files ("in 2 more files"), so its count changes with what is drawn at that moment and can't be compared one for one; the canvas counts every line's matches (33 in the test, as counted from the files' text). Stepping to a folded match opens its fold; to a file not come yet shows it, then the line once it comes |
| Highlighting | the same colors as today for the same file; no frame over 33 ms while the long review is colored | held in both engines: a keyword is drawn in the color today's pane gives it. Each file's text is rendered once by CompMD, hidden, as a fenced block in its language, and its lines' spans are walked into colored runs, cut at the same places as the text. Colors come after CompMD's layout, so the walk waits for them. Coloring while scrolling cost WebKit frames of 38 to 40 ms, so a file is colored once scrolling has been still for 200 ms: a file scrolled to shows plain text for that moment. The long review's worst frame alone, one worker: WebKit 20 ms, Chromium 19 ms; at 16 workers WebKit 24 ms |
| Accessibility | a screen reader is given each line with its number and whether it was added or removed; the keyboard reaches everything the mouse does | held in both engines. A hidden list box mirrors the items shown: each line ("line 62 added: …", "line 62 removed: …"), each file's head, each fold ("60 lines unchanged, folded"), with its place among all the review's lines and whether it is picked. Tab from the pane goes into it, onto a line cursor the canvas draws as a ring: the arrows, Page Up and Down, Home and End move it, the pane scrolling the least that keeps it in sight; Space picks its line, Shift with a move picks on, Enter opens a fold or a comment on the lines picked, Ctrl+C copies them, Escape lets go of the pick and then of the list. Not like a page: a screen reader's own reading past the last line shown doesn't scroll the pane; the cursor does |
| Threads in the diff, Annotations beside the line numbers | the marks and comment boxes as today, a comment box opening moving nothing above it | held in both engines. On the review page today's diff shows each thread's mark at its first line and its lines tinted, the threads themselves in the sidebar, and so does the canvas: the tints are drawn, the marks are today's buttons laid over the canvas at their rows (a click shows the thread in the sidebar, pointing at it marks its lines), the + giving way to them as today. A thread in a fold opens it. With Annotations on, the gutter takes today's room for them, and a line pointed at shows today's buttons for what is behind it. Nothing of these takes a height, so a mark coming or a comment box opening in the sidebar moves no line |
| Split view | the old and new sides of each hunk side by side, the same cases as Unified | held in both engines. A split row is one item holding its two lines, the old at the left and the new at the right, each drawn by the same function as a Unified line in half the width, as tall as its taller side wrapped. Picking, selecting, finding, the keyboard's cursor and the threads work on the lines: a press in a column's numbers picks that side's lines and a drag stays on its side (the comment goes on that side), text dragged in a column copies only that side, the cursor steps down its column. The line read comes back through a switch to Split and back, a removed line too. Not yet: with Annotations on, Split keeps no room for their buttons |
| Zoom, the keys between changes, comments and files, images in a diff | as today | to do |

Not yet like today's rendered side: each block is rendered alone, so the document's heading sizes and spacing
between blocks differ a little, and only the new side is shown.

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
| The prototype: the model | 450 (`pane-items`, `pane-metrics`, `pane-viewport`, `pane-pick`, `pane-fling`) |
| The prototype: drawing and input | 700 (`pane-draw`, `CanvasPane`) |
| Its tests | 960 (unit 620, e2e 340) |
| The DOM pane it would replace | 3,030 (`DiffView`, `DiffCode`, `ReviewFile`, `RenderedSide`, `LineMarks`, `pane-anchor`) |

## Recommendation

What held the cases was the model, not the canvas. The place as what the reader reads and where, heights known from
the items, a scroll naming the item at the top: no layout is read back and nothing is guessed from timing, so nothing
can move on its own.

**Keep the model and draw it in the DOM**, if a first task, a gate, shows it holds there. Every result above is the
canvas's; a DOM pane on the model is untried.

The DOM pane, as it would be built:

- **The pane scrolls itself, as the canvas does.** It is no scrolled element: its rows are placed by the viewport's
  tops inside an element with no overflow, and the wheel, keys, scroll bar and touch go to the model as here. What
  the browser still scrolls by itself (focusing an element in it, a selection dragged past its edge, its find) shows
  as a `scroll` event on that element: it is turned into `scrollBy` on the model and the element's scroll set back to
  0, so the browser's scroll never holds a position of its own. A height changing above the place never writes a
  scroll position, which is where ATM-1490 failed.
- **Only the visible rows, with a margin, are in the DOM, and the rows of a selection too**: a selection keeps its
  rows while it lasts, so its start isn't lost when it is scrolled out of sight, nor the copy with it.
- **Our wrapping, the browser's text.** Every row is one visual line that `rowsOfText` cut, so the browser never
  wraps and the heights are ours. CompMD's highlighting is cut at the same places: a walk over its spans, needed by
  the canvas as well.
- **Rendered Markdown blocks** are measured once and given to the viewport with `setHeight`, which moves only what is
  beyond them.

**The gate**, the first task, a day or two: unified, wrapped and highlighted rows in the DOM on the model, with this
prototype's e2e cases, a selection copied across two screens, and the long review's frame times in both engines. If
it holds, the rest goes on; if it doesn't, the canvas is the fallback, with the list above to rebuild.

What counts as holding, set before it is built:
- every case above holds in both engines, the rare ones 1,000 of 1,000 in WebKit at 16 workers;
- no frame over 33 ms on the long review, scrolled to the end and back, in either engine, measured alone on one
  worker as the `timed` project runs (with 6 workers even the canvas has frames of 42 to 68 ms in WebKit);
- a selection copied across two screens equals the text;
- the browser's own scroll, turned into `scrollBy`, is never seen: its `scroll` event comes after the browser has
  scrolled, so a selection dragged past the edge is checked frame by frame for a frame drawn with both.

The rest, in tasks:
1. Threads and comment boxes as items with heights, and the marks beside line numbers.
2. Split view as items of two columns.
3. The rendered side: its blocks as items with measured heights.
4. Zoom, and the keys between changes and files.
5. The switch: the new pane the default; `pane-anchor.ts`, the provisional measuring, this prototype's canvas (its
   700 lines) and the layout's `canvas` flag removed.

The size is a guess: split view, threads and the rendered side aren't in the prototype and are most of today's 3,030
lines. More than one sprint is likely.
