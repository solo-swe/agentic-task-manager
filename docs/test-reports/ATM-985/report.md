# Test report: ATM-985, a new document in split view

Tested on 2026-12-13 in Chromium (Playwright) against this branch's build, on the e2e fixture's review CR-2. It has
an added file (`docs/b.md`) and changed ones (`src/a.rs`, `README.md`). The screenshots come from the e2e test
"split, a new document: one column across the card, labeled New file; a changed file is split", which checks the same
things by measurement (the column at over 90% of the card's width).

## Results

| Check | Result |
|---|---|
| Split view, an added file: one column across the card, labeled "New file", no empty old side | ✅ |
| Rendered view, an added file: one page across the card, labeled "New file" | ✅ |
| A changed file keeps both sides | ✅ |

## Screenshots

The diffs in split view. `docs/b.md` is new: one column across the card, under "New file". `src/a.rs` keeps its two
sides:

![Split view](01-split-page.png)

The new file in the rendered view: one page across the card:

![Rendered view of the new file](02-rendered-new-file.png)

A changed file, still split:

![A changed file, split](03-changed-file-split.png)

## Seen, not part of this task

Each run of the diff has a code-block header ("rust 2 lines" and a Copy button). That is CompMD's code-block chrome,
which the diff view draws per run since CompMD 0.20.0 (ATM-965). It is reported separately.
