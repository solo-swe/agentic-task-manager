+++
id = "01a235bb-2298-7186-8263-46d2f02aa0dd"
number = 244
title = "Submit review: a refresh no longer empties the summary; the closing not reproduced"
status = "open"
tasks = ["ATM-863"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T07:49:46Z
updated = 2026-12-02T16:07:47Z
+++

The Submit review form in the tab-focused layout (inbox IN-20).

## What I found
- **Reproduced and fixed:** a refresh that moves the review's `updated` (an agent's reply, a new round) emptied the summary being written. The page treated any such change as "your decision was made". Now only the user's own decision, sent and then seen back, empties it (`ReviewPage.svelte`, `decided`).
- **Not reproduced in the e2e harness:** the form closing at once. In the tab-focused layout (Chromium and WebKit), the form opened from the title bar stays open: with and without drafts, a moment later, while typing, and across a refresh that brings an agent's reply. If it still closes in the app, it comes from something the harness doesn't have (the real title bar, Tauri's window events). ATM-866 (a reply moving the scroll and losing a half-written comment) looks at the same refresh path and may find it.

## To check
- Try it in the app: open Submit review in tab-focused while an agent works on the review, and type.
- The new specs: `app.spec.ts` (tab-focused, a refresh keeps the form and the summary) and `reviews.spec.ts` (with drafts, both tagged `@webkit`); the component test now covers the reply case.
