+++
id = "01a290bf-b281-7136-a518-56b0fa239aa1"
number = 486
title = "Each line of a review owned by the task that wrote it"
status = "approved"
tasks = ["ATM-1129"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T00:00:11Z
updated = 2026-12-20T00:48:53Z
+++

Each line a review's range changes is the task's whose commit wrote it (ADR-018 §4.3). The commit counts when a task records it, or when its subject's scope names a task key (`feat(ATM-1): …`). The review's own lines are its tasks'.

**What to check**

- atm-review: `CommitOwners::apply` gives each line of a recorded commit its task. The cache keeps the attribution by commit messages alone (`owners-f1-<key>.json`) and applies the task record on each read, so the record can change without a stale cache. A change with a submodule pointer isn't kept.
- atm-lib `review_pages::review_lines`: per file, whether it is the review's (`in_review`) and which new lines added and which old lines deleted are its tasks'. It is answered only for a view from a commit to a commit with at least one task key, and is on the page's `view.files[].review_lines`.
- `atm review show CR --round N` ends with "This review's lines (its tasks'):", one line per file (`lines 2, 4; deleted 2`, `the whole file`, `another task's`). With `--json`, the same is `review_lines`. The agent docs say so.
- Dashboard: the files sidebar shows *This review* (the default) or *Everything in the range*, offered only when the range holds a file that only another task changed. *Color this review's lines* (the palette button in the Lines group, off by default) grays other tasks' changed lines. Both are kept with the layout.
- Test report: docs/test-reports/ATM-1129/README.md.

**Deviations**

- A line's history (which commits touched it) is left to ATM-1133, which owns line annotations.
- No FileHistory or `path_in`: lines are placed by reverse blame, and git follows renames.
- Projects whose tasks have no keys (`T-1` IDs) get no split: the page looks as before.
- A binary file, or one only renamed, counts as the review's whole file when the review's tasks touched it.
- The working-copy view has no split.
- The color button sits in the toolbar's Lines group. The Layout menu and document bar are ATM-1138's.

**Tests**: atm-review attribution and cache, atm-lib ownership (5), the page route, the CLI text, CLI suite `reviews/keys.test.mjs`, unit `page.test.ts`, e2e `reviews.spec.ts` (*This review lists its own files…*). Full checks pass: Rust 3308, CLI suite 1055, Vitest 4302.
