+++
id = "01a29fd0-9cc5-75f8-8efa-b8e44f034e67"
number = 529
title = "Review model 4e: a draft is a comment with state Draft"
status = "approved"
tasks = ["ATM-1175"]
author = "claude:1e915263"
reviewers = []
baseline = "be7c4e1296c2031b9e99582ee7208dec5d2071d4"
created = 2026-12-22T22:12:58Z
updated = 2026-12-22T23:31:57Z
+++

A draft is now just a comment in the review store with state Draft (`[draft]` in comments.md). Nothing else on top.

**Removed**
- The drafts side store (atm-db `draft_store`, the runtime's `draft_store()`), `d1` IDs: drafts take the review's
  comment IDs (`c7`).
- Unfinished drafts and autosave (ATM-883: `autosave.ts`, the resume effects, the `unfinished` field).
- Refusals kept on a draft (ATM-1127: `refusal`, the "kept as drafts" handling in a decision).

**Added**
- `ReviewStore::remove_comment`; `edit_comment` takes the whole `CommentContent`; a write's `chain` is `None` when the
  chain is a draft's (not served).
- atm-review rules: `draft_comment`, `draft_reply` (to a published comment only), `publish`, `remove_draft`; only the
  draft's author may edit, publish or remove it. A reply to a draft is refused.
- atm-lib `review_drafts` is a thin layer on those rules; a decision publishes the author's drafts in order.

**To check**
- The model: one state attribute on a comment, served reads hide drafts.
- `docs/security-architecture.md`: I11 and the new ATM-1175 entry: drafts are now committed with the review folder,
  readable by anyone with the repository, served only to their author until published.

Checks: Rust tests (3650), clippy, vitest (4446), `pnpm run check`, CLI suite (1089), review e2e specs (svelte 175,
webkit 28).
