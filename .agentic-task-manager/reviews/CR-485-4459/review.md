+++
id = "01a290ac-f0d3-752d-948b-3cbab5854459"
number = 485
title = "Comments anchored to their line's blame origin, followed through every round"
status = "approved"
tasks = ["ATM-1130"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T23:39:42Z
updated = 2026-12-20T00:45:58Z
+++

ADR-018 §11 task 3: a comment is anchored to its line's blame origin and found again in every later round; outdated (naming the commit that changed its line) or lost when it isn't, its snippet kept.

## The model, no I/O (1d485d8)
`atm-review::code_review`: `Anchor` (Line, Live, File, Review), `anchor_at`, `live_anchor_at`, `Snippet`, `place`, `Chain`, `Comment`, `CommentState`, `Resolution`, `CodeReview::approval`, `LiveReview`, `reanchor_live`; atm-vcs `line_origins` (git and the fake agree, an integration test).

§11.1's cases, each a row of a table (`anchor/tests.rs`, `chain/tests.rs`, `live/tests.rs`):
- anchor_at: a line from the base, a line a commit changed, the root commit's lines, a span (its first line's origin), a file not in the commit, a line past its end, version control failing.
- place: in the same commit, lines added above it, its file renamed, its line changed (outdated by that commit), its line deleted, its file deleted, its origin not in head's history (lost), an amended commit on no branch (lost), version control failing.
- approval: open chains refuse it, naming those the reader sees; resolved, drafts and others' drafts; publish rules.
- reanchor_live: committed whole, in part, discarded, the nearest of two equal lines, a new baseline, a vcs error.

## Wiring (35709b0, d9f3a76, 4017a3e, 017a192, 3741748)
- A comment, and a draft, stores its first line's blame origin as it lands (`comments.md`: `<!-- origin <commit> <path>:<line> -->` under its heading). Older comments have none and are placed as before.
- On a round that ends at a commit, a comment is taken on any file: "isn't one of the files round N shows" goes. Working and files rounds keep the check. A commit this clone hasn't gives no origin rather than a refusal.
- The page places a chain with an origin by following its line to the shown round's commit: on its line (`path` when a rename moved it), or drifted to where it was made with `outdated_by`. An outdated or lost thread now shows once, as its note with its snippet and a link to where it was made, never as a comment on the whole file.
- `atm review comments` ends with "Where they stand": each thread on its lines, its text changed, outdated (the commit) or not found, in the latest round. Its JSON is unchanged.
- `atm vcs commit` anchors live reviews' comments whose line the commit took in (`reanchor_live`, through a new `ReviewStore::set_origin`, in the store contract).

## Deviations to look at
- `place()` follows the line with one reverse blame from the origin commit to head, not the ADR's `path_in`/`changes_to` sketch: git does the rename following and names the commit that changed or deleted the line.
- The outdated note names the commit, not its task: a task records only its last commit, so naming the task needs a commit-to-task map. A follow-up if wanted.
- At `atm vcs commit`, a live comment's line is found by its quote's first line, which a commit put in, nearest to where it was; the working round doesn't keep the whole line.
- Placement by origin is on the new side of rounds ending at a commit, from the round a comment was made on; the old side and earlier rounds are placed as before.

## Tests
Unit: everything above, the store contract, the route (`a_comment_whose_line_a_later_round_changed_is_answered_outdated_naming_the_commit`), the CLI's standing lines, dashboard `page.test.ts`. CLI suite: a comment on `a.txt` made on a round that changed only `b.txt`, followed through a line added above it, then outdated. e2e: a comment followed to the file a rename moved it to; an outdated one with its commit, snippet and link. Report: `docs/test-reports/ATM-1130/`.

Full checks: 3297 Rust tests, clippy, fmt, ast-grep, the CLI suite (1054), the dashboard's unit, component and repository checks, svelte-check, ESLint. The full Playwright run includes the screenshots whatever its filter. Under that load, review-page.spec's update-arrival tests (and one Mermaid test) fail; all of them pass when run alone. Reported separately.
