+++
id = "01a23b38-2049-731b-9040-01c6e7ceeda2"
number = 261
title = "Comments and replies being typed kept as unfinished drafts"
status = "approved"
tasks = ["ATM-883"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:24:23Z
updated = 2026-12-03T09:56:03Z
+++

## What it does

A comment or reply box being typed in is kept as one of your drafts, marked **unfinished**, about a second after you stop typing, and updated as you go on. Leaving the page (another tab, a reload, the app closed) no longer loses it: opening the review again reopens each box with its text, where it was:
- a comment on lines: at its file's lines (a folded run is opened for it), in the source or the rendered view;
- a reply: under its comment;
- a comment on the review: in the Overview's conversation.

Sent (*Comment now* / *Reply now*), added to your review (*Add to my review*: a normal draft is made as today), canceled or emptied: its unfinished draft is removed.

## The look (to settle here)

An unfinished draft is **never shown as a draft**: it is the box itself, opened again with the text, so there is no separate "unfinished" mark. It isn't counted on *Submit review*, isn't sent with a decision, and doesn't block Approve. If you'd rather see them marked (a "Not added to your review" line under the box, say), that's a small change.

## How

- **atm** (`review_drafts.rs`): a draft's `unfinished` (left out of the file when false, so older drafts read the same). Sending with a decision skips unfinished ones; the approval check and the page's `can` don't count them; `atm review draft list` marks them `, unfinished`. The drafts routes and app commands take it through the existing `NewDraft` (no new route or command).
- **The page**:
  - `autosave.ts`: the saver: per box, a pause (800 ms), one draft added then updated, removed on drop, saves in order, and what waits saved at once when the page goes.
  - `unsent.ts`, the in-page memory every box already reports its typing to, now passes typing on to the saver when the box says where its comment goes. It also keeps the memory while the same review is shown again (another review's page still starts with none), so a tab switched back to has the text even before its last save lands.
  - `ReviewPage` opens the boxes from the unfinished drafts; a box with two keeps the latest and removes the other.
  - `DiffView` reopens a file's comment at its lines (`rowsOf`/`foldOver` in `diff.ts`).
- Where drafts can't be kept (no `onautosave`), it's the in-page memory as before.
- Docs: the drafts route in `docs/multi-project-api.md`, and I11 in `docs/security-architecture.md` (a new field on an existing route; no new entry point).

## Tests

- Rust: an unfinished draft kept, listed and edited, never sent with Request changes, Publish comments or Approve, and not in an approval's way; only unfinished: nothing to publish; the field left out when false.
- Unit: the saver's timing (the pause, one add then updates, drop before and during a save, resume, flush, a draft gone, a store refusing or throwing, boxes apart); `unsent` passing typing on, resume, the same review kept and another cleared, the leaving page's own saver; `withDrafts`/`boxOf`/`unfinishedBoxes`; `rowsOf`/`foldOver`; DiffView reopening at lines, on folded lines, nowhere, read-only; ReviewPage counting, reopening, updating, cancel, the older duplicate removed, Comment now.
- e2e (`@webkit`), in the browser and both app layouts: a comment on line 2 and a reply typed, kept unfinished; another tab and back (app); opened again from nothing: both boxes with their text, the comment at Line 2, none shown or counted as drafts; typed on: the same draft updated; Reply now: sent and its draft removed; Cancel: the comment's draft removed.
- The e2e fixture now plays the app's comment, reply and draft commands and documents at a revision.

## To check

In the app: start a reply and a line comment on a review, switch tab and back, then quit and reopen the app: both boxes are there. Send one and cancel the other; `atm review draft list CR-N` shows nothing left.
