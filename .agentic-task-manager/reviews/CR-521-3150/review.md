+++
id = "01a29625-2a94-75b8-ac19-0bd5c4f03150"
number = 521
title = "A review pane jumps down while scrolling up"
status = "approved"
tasks = ["ATM-1174"]
author = "claude:04883633"
worker = "claude:1e915263"
taken_from = "claude:04883633"
taken_at = 2026-12-22T06:42:20Z
reviewers = []
baseline = "d37b44b81a2a7940f80a2e227c18a6f9234100ce"
created = 2026-12-21T01:09:07Z
updated = 2026-12-22T06:46:53Z
+++

Scrolling up through long rendered documents, the review's pane jumped back down. In WebKit, the app's engine, it went to the end of the review, again every time it got to the same place.

**The cause:**
1. A card far below the view gives its diff back (ATM-587), standing in at the height it had.
2. When the card comes near again, above the reader, it is made again.
3. While its CompMD page draws, the card stood **a line high**, not at that height: about 12,000 px shorter for that moment.
4. The pane was pushed to its new end, and once the document was drawn, WebKit's scroll anchoring threw it to the end of the review.

**The fix:** `ReviewFile` already kept a diff that is still loading at its estimate (ATM-615). A CompMD page still drawing (`data-compmd="loading"`) now counts too: the card keeps its height, and isn't measured while drawing.

**What to check**
- `ReviewFile.svelte`: the `DRAWING` selector, used where a card is measured as it gives its diff back, and the same selectors in `.review-file-body:has(…)`.
- The new e2e test, tagged `@webkit`: four long Markdown files, Rendered and Unified. It scrolls down to the end with the wheel, then up to the top, a step at a time, waiting until each step has settled.
  - Without the fix it fails in WebKit: 25,946 → 37,146 px, six times, and never reaches the top.
  - With the fix it passes in WebKit and Chromium.

**Ruled out while finding it**
- Turning off the browser's scroll anchoring for every review (it is off only for live and held reviews) hid most of the jump, but the pane was still pushed by the card shrinking. I left it as it was.
- No code of the page set the pane's scroll at the jump.

**Checks:** dashboard unit (2,399), integration (945) and checks (1,100), svelte-check, eslint, prettier, and the reviews spec in Chromium (133 passed).
