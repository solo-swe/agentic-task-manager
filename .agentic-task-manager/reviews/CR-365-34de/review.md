+++
id = "01a26eb2-9306-72f1-9a8c-26d5723934de"
number = 365
title = "Split view of a one-sided file: one column, labeled"
status = "open"
tasks = ["ATM-985"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T09:18:46Z
updated = 2026-12-13T09:18:46Z
+++

In split view, a file with one side (added, or deleted) now gets the whole width, labeled **New file** or **Deleted**. It used to get half the width, next to an empty side. This is ATM-IN-38.

**How** (`DiffView.svelte`)
- `oneSide` is `added`, `deleted` or none, worked out once the sides have loaded.
- `layout` is what gets drawn. For a one-sided file in split view, it is one column across the width, the way unified draws it.
- `mode`, the switch, stays at Split. So the Split button stays pressed, `data-mode` still says `split` (the e2e specs read it), and the next file that has both sides is split again. `data-one-side` marks the file.
- **Source view:** a small label above the column.
- **Rendered view:** a single page labeled New file or Deleted. The old "Before (deleted)" label becomes "Deleted".
- A comment on such a file goes on its one side, as in unified view.

**Tests**
- Component tests (`DiffView.component.test.ts`):
  - an added and a deleted file in split view, in the source view and the rendered view;
  - a file with both sides afterwards is split again;
  - a comment on an added file.
- Two existing tests had pinned the old layout of a new file (padding lines on the old side). They now check the single column.
- E2E (`reviews.spec.ts`): the review page's new document `docs/b.md` is one column at least 90% of the card's width, labeled New file. The rendered view shows one page, and `src/a.rs` keeps its two columns.

**To check:** what the label looks like on a review with a new file, in split view, in both views.
