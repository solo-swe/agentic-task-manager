+++
id = "01a229e6-584d-72b9-a533-0c79707146c6"
number = 194
title = "ATM-794: a find bar for the document viewer and a review’s diffs"
status = "approved"
tasks = ["ATM-794"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T00:41:31Z
updated = 2026-11-30T01:58:00Z
+++

IN-12: find in the document viewer and in a review's diffs. ⌘F (Ctrl+F elsewhere) opens a find bar. You type text; the bar shows the count ("2 of 5"), Enter or ⇧Enter and the arrows go to the next or previous match and wrap round, and Escape or × closes it.

**Matching** (`lib/find.ts`). It reads the page's text as `findTextFragment` already did for text-fragment links (T-391): one run across inline elements such as highlighted tokens and links, whitespace collapsed, any case, and a space between blocks. I moved that reading into `textIndex`; `findTextFragment` now uses it, unchanged in behaviour (its 27 tests pass). Matches are marked with the CSS Custom Highlight API (`::highlight(atm-find)`, with the current match stronger), so CompMD's DOM is never changed, which keeps to the CompMD boundary. CompMD has no find API, so this is the viewer's own.

**The document viewer.** It searches the page CompMD drew and scrolls a match into view in the viewer's own body, only when the match is out of view. The bar sits at the body's top right and stays there as the document scrolls. Escape closes the bar first, then the contents, then the viewer. A diagram's frame isn't searched: it's sandboxed.

**A review's diffs.** The page draws only the files near the view, so:
- in the files drawn, it searches every card (both sides, their paths and comments) and marks the matches;
- files further down, not drawn yet, whose patch has the text are counted apart ("in 2 more files");
- next past the last drawn match goes to the next such file, waits until it's drawn, and shows its first match; previous goes to its last.

Not covered: what a rendered Markdown side shows is matched as drawn, but "further down" is decided from the patch's text, so a rendered side's wording may differ from its source.

**Tests:**
- unit (`find.test.ts`): any case, several matches per line in order, none for no match or an empty query, across inline elements, blocks a space apart, whitespace, no overlapping, and stepping round.
- e2e, Chromium and WebKit: in the viewer, the count, the marks, Enter, ⇧Enter, the arrows, no match, Escape closing the bar then the viewer, and a far match scrolled into view with the bar staying at the top. In the diffs, both sides marked, next, and Escape; and a 120-file review whose last, undrawn file has the text: "in 1 more file", then Enter goes there and marks it.

The page grew about 6 kB (the bar and the matching).

Checked: `pnpm run check`, the unit tests (2153), and the full functional e2e (658 passed).
