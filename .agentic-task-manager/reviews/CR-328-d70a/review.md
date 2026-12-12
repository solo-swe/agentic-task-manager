+++
id = "01a265b1-7931-70d2-8baf-324be8d7d70a"
number = 328
title = "Final view no longer flickers on refresh"
status = "approved"
tasks = ["ATM-910"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:20:59Z
updated = 2026-12-12T05:02:56Z
+++

The Final view flickered as the review page read the review again: every few seconds on a live review, and after a reply or a comment.

**Cause.** `ReviewFile` passes `path={file.path}` to `DiffView`. Each refresh gives a new `file` object, and in Svelte 5 a prop read from a new object notifies its readers even when the string is the same. DiffView's `$effect(() => { void path; … limit = CHUNK })` ran again on every refresh. A file longer than 100 lines was then cut back to its first chunk and redrawn a chunk at a time, its CompMD blocks blank until drawn. Final shows each file whole, so it hit this the most.

**Fix** (`DiffView.svelte`): the reset to the first chunk is now in the existing `shownPath` effect, which compares with the path last shown. So it happens only for another file.

**Check**
- `ReviewFile.component.test.ts`: a 250-line file in Final, given again as a refresh gives it (a new entry, a new revision of the same text), keeps its 250 rows, the same nodes. A changed last line redraws only itself. Without the fix it drops to 100.
- `reviews.spec.ts`:
  - Final across refreshes: the same review changes nothing in any file, and a reply shows in its chain only.
  - Final on a live review (source and rendered, also in WebKit): three new revisions of a 300-line file and a Markdown file redraw nothing, with no blank and no rows dropped. Without the fix: 523 DOM changes, a blank, and rows down to 100.

Reviews spec 112 passed (svelte), 27 (webkit). vitest 3090, svelte-check 0, eslint clean.
