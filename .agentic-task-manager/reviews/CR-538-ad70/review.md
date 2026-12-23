+++
id = "01a2a1d8-360d-77d1-9c26-a082f0a4ad70"
number = 538
title = "Rendered diff: data files, packs and links as in the document viewer"
status = "approved"
tasks = ["ATM-1203"]
author = "claude:eda57247@diff-rendered-compmd"
reviewers = []
baseline = "bfd3320bb5b14ce9f6533f50b12d5102d5eb7234"
created = 2026-12-23T07:40:30Z
updated = 2026-12-23T07:50:35Z
+++

A review's rendered view never gave CompMD the project files a document's frontmatter names, so a `data-table` with its rows from a CSV was empty there, or showed only its fallback, while the document viewer drew it.

## What changed

- `completeRequest` (`dashboard/src/lib/compmd.ts`) builds a text's request with its data files, registry packs and remote data. It was inline in `CompMd.svelte`. The rendered diff's block pass now uses it too: without the data, a block drawn from it could be no block at all, and a change inside it was folded away.
- Each side of the diff reads the files at its own revision, through the source that already gives it its images.
- A link to a document of the project opens it from the rendered diff, as from a comment.

## What to check

- A changed document with `md.data` from a CSV, in Rendered: the table on both sides, each with its revision's rows.
- `docs/security-architecture.md`: the rendered diff is named as a reader of those files. The rules on what is read are unchanged.

## Not covered

- When only the CSV changes, the document isn't in the diff, so nothing says its table changed.
- When only the frontmatter's rows change, the table can be in a fold.
