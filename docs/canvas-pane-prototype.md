# The review's diffs pane on one canvas: the prototype and what it showed (ATM-1492)

The code review's middle pane, every file's diff, drawn on one canvas from a model of its own, behind the review
layout's `canvas` flag (`atm-review-layout` in local storage). Its purpose: to decide, on evidence, how the pane keeps
its place, after ATM-1489 and ATM-1490 showed that correcting the browser's scroll after it lays out keeps failing.

## The model

Small modules, none of which knows about the canvas, each unit-tested:

| Module | What it is |
|---|---|
| `pane-items.ts` | The pane's items in order: each file's head, its rows (in split view a row holding its two lines), folds, rendered blocks, a binary file, one item for its lines until its text comes, a gap. Every item has an ID that stays through every change. |
| `pane-metrics.ts` | Each item's height from fixed metrics: a line is 20 px at 100%, a long line wraps at the pane's (or its column's) width, cut between graphemes at their measured widths. |
| `pane-viewport.ts` | Where the pane is: what the reader reads (a file, a line on one side) and its distance from the pane's top. Everything on screen is worked out from that. A height that changes moves only what is on the far side of the place. A scroll moves the place, then names the item now at the top. |
| `pane-pick.ts`, `pane-select.ts` | Lines picked by press and drag, for a comment; text selected, as the files have it. |
| `pane-find.ts`, `pane-colors.ts`, `pane-threads.ts`, `pane-jump.ts`, `pane-access.ts` | Find over the model; highlighting's colored runs; the threads' places; the places the keys between changes and comments land on; what a screen reader is told of each item. |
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

## Nothing given up: each part built on the canvas

Each part the canvas would give up, built with our own code on the same model, one at a time. What counts as it
holding is set before it is built.

| Part | What counts as holding | Result |
|---|---|---|
| Text: select by dragging on it, copy (Ctrl+C, the menu's Copy) | the copy equals the files' text: a wrapped line stays one line, tabs kept, a selection over two files leaves their heads out, a drag past the edge over more than two screens copies from where it began; Escape clears it | held in both engines. A press on the line numbers picks lines for a comment, a press on the text selects text, as today's pane. One function cuts a line, so a press, a selection and the height read the same cuts |
| The rendered Markdown side | a picture finishing above the line read, while scrolling up, moves the line read not; every frame scrolled moves the line at the middle by exactly the scroll | held in both engines. Each rendered document is one item: today's rendered side (`DiffView` in its rendered view, without its head), the whole document laid over the canvas at the model's place, its height estimated from its lines until measured. So everything CompMD renders is rendered as today, a document's spacing, its components, the old side and the rendered diff's marks included. A height change inside the document keeps the line read where it is. The line read is the rendered text at the pane's top (the deepest element there), noted only while the document's height in the DOM is the one the model has, so a change not yet given to the model is never noted over. Before the new height goes to the model, the place is set so that element stays where it was, whether the change is above it or below it. The cases: a picture finishing above the line read, and one finishing below it, each checked on the paragraph read and on its number. The one below fails without the hold (the line jumps by the picture's height); the one above is held by the model's own rule as well |
| Find | the same matches and count as today's find, folded lines and files not loaded yet included | held in both engines. It searches the model, not what is drawn: a line matches as today's find matches (case ignored, any run of whitespace for a space), in every row, in the lines folded (from the file's text) and in a file not come yet (from its patch). Today's find counts only the lines its pane has drawn and names the other files ("in 2 more files"), so its count changes with what is drawn at that moment and can't be compared one for one; the canvas counts every line's matches (33 in the test, as counted from the files' text). Stepping to a folded match opens its fold; to a file not come yet shows it, then the line once it comes. In the rendered view a document matches on the words a reader sees (CompMD's rendered text, not the Markdown), is counted from its patch until it has come, and its matches are marked in the document with the browser's highlights, the current one brought into sight |
| Highlighting | the same colors as today for the same file; no frame over 33 ms while the long review is colored | held in both engines: a keyword is drawn in the color today's pane gives it. Each file's text is rendered once by CompMD, hidden, as a fenced block in its language, and its lines' spans are walked into colored runs, cut at the same places as the text. Colors come after CompMD's layout, so the walk waits for them. Coloring while scrolling cost WebKit frames of 38 to 40 ms, so a file is colored once scrolling has been still for 200 ms: a file scrolled to shows plain text for that moment. The long review's worst frame alone, one worker: WebKit 20 ms, Chromium 19 ms; at 16 workers WebKit 24 ms |
| Accessibility | a screen reader is given each line with its number and whether it was added or removed; the keyboard reaches everything the mouse does | held in both engines. A hidden list box mirrors the items shown: each line ("line 62 added: …", "line 62 removed: …"), each file's head, each fold ("60 lines unchanged, folded"), with its place among all the review's lines and whether it is picked. Tab from the pane goes into it, onto a line cursor the canvas draws as a ring: the arrows, Page Up and Down, Home and End move it, the pane scrolling the least that keeps it in sight; Space picks its line, Shift with a move picks on, Enter opens a fold or a comment on the lines picked, Ctrl+C copies them, Escape lets go of the pick and then of the list. Not like a page: a screen reader's own reading past the last line shown doesn't scroll the pane; the cursor does |
| Threads in the diff, Annotations beside the line numbers | the marks and comment boxes as today, a comment box opening moving nothing above it | held in both engines. On the review page today's diff shows each thread's mark at its first line and its lines tinted, the threads themselves in the sidebar, and so does the canvas: the tints are drawn, the marks are today's buttons laid over the canvas at their rows (a click shows the thread in the sidebar, pointing at it marks its lines), the + giving way to them as today. A thread in a fold opens it. With Annotations on, the gutter takes today's room for them, and a line pointed at shows today's buttons for what is behind it. Nothing of these takes a height, so a mark coming or a comment box opening in the sidebar moves no line |
| Split view | the old and new sides of each hunk side by side, the same cases as Unified | held in both engines. A split row is one item holding its two lines, the old at the left and the new at the right, each drawn by the same function as a Unified line in half the width, as tall as its taller side wrapped. Picking, selecting, finding, the keyboard's cursor and the threads work on the lines: a press in a column's numbers picks that side's lines and a drag stays on its side (the comment goes on that side), text dragged in a column copies only that side, the cursor steps down its column. The line read comes back through a switch to Split and back, a removed line too. Not yet: with Annotations on, Split keeps no room for their buttons |
| Zoom, the keys between changes, comments and files, images in a diff | zoomed, the code and its numbers drawn at the zoom, the line read staying; the next and previous change and comment landing on each in turn, in files not come yet too, a comment's thread shown; an image file's pictures before and after, another binary file listed, nothing moving | held in both engines. Zoom scales the code's font and line height, the gutter measured again; the place's own item grows upward as any item does, so the line read keeps its bottom edge; rendered blocks are zoomed in their DOM and measured. The keys and buttons go to the first line of each run of changed lines (a split row changed on either side, a changed rendered block), or each line a thread starts on, from the last one reached or the pane's top; a file not come yet is shown, then its first (or last) one once it comes; the one reached is marked in the gutter. The file keys were the page's already. An image is an item laid over the canvas as the rendered blocks are, today's before and after pictures, measured; another binary file says it is listed, not shown |

## What the canvas had to build, and what is left

Everything the DOM gave for free was built on the model, with our own code and no new dependency:

- **Selecting and copying text**: hit tests on the cut of each line, the selection drawn, the copy from the model's
  text.
- **Find**: over the model, folded lines and files not come yet included (today's find counts only what is drawn).
- **Accessibility**: a hidden list box of the lines shown, and a keyboard cursor that reaches what the mouse does.
- **Highlighting**: CompMD's own render, walked into colored runs.
- **The rendered Markdown side, images, thread marks, Annotations**: DOM laid over the canvas at the model's places,
  measured where they have a height.
- **Split view, folds, picks, the marks of find and threads**: drawn and hit-tested by the one function that cuts a
  line.

Found by the review of round 5 and built in round 6, each with its case:

| What today's pane did that the canvas didn't | Now |
|---|---|
| A long line, wrapping off, scrolled sideways | the wheel sideways (or with Shift; each wheel event goes the way it goes most, so a trackpad's slight drift sideways while scrolling down moves nothing sideways), the arrow keys, a scroll bar under the text, a selection dragged past the text's edge, a find match far right brought into sight; the numbers stay; Split's two sides scroll together |
| The pane drawn again on a change of theme or mode, the code in the new colors | a change of the page's theme, mode or colors, or of the system's light and dark, draws the pane again and colors the code again |
| A long file colored without stopping the page | the code is colored in parts of 60 lines, those on screen first, each begun 20 lines earlier so a part rarely starts inside a comment; a new file of 6,000 lines, alone: worst gap 25 to 36 ms in Chromium (4,200 ms before) |
| Only the files near what is shown asked for (ATM-1403) | a file's patch and text are asked for within a screen of what is shown, every patch while find has a query; 300 files open with a handful of requests |
| A word picked by a double click, a line by a triple click, everything by Ctrl+A | as in the browser, the word of letters, digits and underscores |
| A tap in Split on the side tapped | the tap's own place |

What is left, none of it a case that failed:
- a screen reader reading on by itself stops at the last line shown: the cursor scrolls the pane, its own reading
  doesn't;
- the browser's own find (Ctrl+F in the browser, not the page's find bar) sees nothing on the canvas;
- a rendered document is DOM, so its lines are not picked, selected or read by the canvas's own code: they work as
  in today's rendered side;
- Split keeps no room for Annotations' buttons;
- the text's right-click menu is the canvas's, not a text menu (Copy works by the keys);
- a coloring part that begins inside a comment longer than 20 lines is colored as code, and stays so: a part is
  colored once;
- Ctrl+A selects the lines of the files that have come, the others left out without a word (today's pane copies what
  it has drawn, the same limit): it could ask for them, or say so.

These were things nobody had to think of before the canvas, and there will be more: the switch waits for a list of
everything today's pane does, gone through one by one, not only for this list.

## Size

| | Lines |
|---|---|
| The model | 1,090 (`pane-items`, `pane-metrics`, `pane-viewport`, `pane-pick`, `pane-fling`, `pane-select`, `pane-find`, `pane-colors`, `pane-access`, `pane-threads`, `pane-jump`) |
| Drawing and input | 1,840 (`pane-draw` 310, `CanvasPane` 1,530) |
| Its tests | 2,600 (unit 1,420, e2e 1,180: 44 cases) |
| The DOM pane it would replace | 3,030 (`DiffView`, `DiffCode`, `ReviewFile`, `RenderedSide`, `LineMarks`, `pane-anchor`) |

The long review's frames, measured alone on one worker. With the files asked for as they come near (round 6), the
scroll down at 1,000 px a frame asks for them as it goes: median 16.0 ms and worst 46 to 64 ms in WebKit, median 16.7
ms and worst 32.5 ms in Chromium; the scroll back up, every file come: worst 18 to 22 ms in WebKit and 18 ms in
Chromium. Before round 6, every file asked for at once before the scroll: worst 22 ms and 20 ms. The worst frames
going down are the page taking a file's patch as it comes, the same work today's pane does for each file (ATM-1403).
The 33 ms set for the long review stays the aim, and this scroll down misses it in WebKit.

A new file of 6,000 lines, the longest gap while it opens, alone: Chromium none over 50 ms (today's pane 100 ms),
WebKit 71 ms (today's pane 64 ms).

## Recommendation

What held the cases was the model, not the canvas. The place as what the reader reads and where, heights known from
the items, a scroll naming the item at the top: no layout is read back and nothing is guessed from timing, so nothing
can move on its own.

With every part built, there are two ways on, each on the same model:

- **The canvas, as it stands.** Complete, every case held in both engines, 2,930 lines against today's 3,030. What is
  left is the short list above. It draws its own text, so everything text does is ours to keep: a new text feature
  (a right-click menu, a spell check, a new kind of mark) is built here, not given by the browser.
- **The model drawn in the DOM.** The browser's text back (native selection, the browser's find, a screen reader
  reading on), and less of our own drawing and hit testing. Untried: a gate first, below, and then the parts built
  again for the DOM, where the canvas already has them.

**Recommended now: the canvas.** It is built and it holds; the DOM pane would spend a gate and a rebuild to win
the short list above, of which only the screen reader's own reading matters much, and the list box mirror can grow to
hold more than the lines shown. The way to the switch:
1. Use it for a while as the layout's `canvas` flag, on real reviews, in the app on macOS too.
2. A list of everything today's pane does, gone through one by one, each missing one a task with its case; the left
   items above among them.
3. `CanvasPane.svelte` split: it holds the input, coloring, find, the cursor, jumps, Annotations and drawing, testable
   only in a browser; coloring, the pointer's presses and drags, and the keyboard's cursor each a module of its own,
   unit-tested as the model is.
4. The switch: the canvas the default; the DOM pane (`DiffView`, `DiffCode`, the diff part of `ReviewFile`,
   `RenderedSide`'s diff use, `pane-anchor.ts`) removed with the flag.

If the DOM way is chosen instead, the gate below comes first.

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
- **A rendered document** is one item, today's rendered side, measured and given to the viewport with `setHeight`,
  the line read held through each change of its height.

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

After the gate, the parts built on the canvas would be built again for the DOM: the model's modules carry over as they
are (1,090 lines), the drawing and input (1,840) don't.
