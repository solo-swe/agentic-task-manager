+++
id = "01a23b22-b17f-74c0-bc9c-7ab19c81e03d"
number = 260
title = "Submit review opens after a draft swaps Approve for it"
status = "approved"
tasks = ["ATM-886"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:00:59Z
updated = 2026-12-03T09:05:22Z
+++

## Root cause

The decisions' popover has one of two buttons, depending on whether Approve may be pressed:
- Approve may be pressed (no open comments): Approve, with a ▾ that opens the form;
- it may not be: *Submit review*, which opens the form.

A comment drafted on the page makes Approve refused (the draft would be open), so the ▾ is swapped for *Submit review* **inside the same Bits UI popover**. Bits UI keeps the trigger it was first given and places the form against it: the form then opened (`data-state="open"`, `aria-expanded` true) against the ▾ that was gone, and was drawn hidden. A reload, or a tab switch and back, mounts the page again with *Submit review* as the first trigger, which is why it worked again later (an agent's reply was a coincidence of time). A review opened with drafts already there (ATM-863's test) never swaps, so it was never seen.

## Fix

`ReviewPage.svelte`: the popover is keyed on whether Approve is refused, so each of the two buttons gets its own popover. The form's open state and summary are the page's, so they carry over a swap.

## Tests

- `app.spec.ts`: *tab-focused, a draft written on the page turns Approve into Submit review, whose form opens* (`@webkit`): opens with Approve, a draft arrives, Submit review opens the form, it stays, Request changes sends. It failed before the fix in Chromium and WebKit (form hidden) and passes after.
- No unit test: the cause is in the component's use of Bits UI, and jsdom draws no placement, so a component test couldn't see it.
- Checks, unit tests, the review and app specs, and the functional suite pass. The first full run (`pnpm run test:e2e`) exited 1 with its output cut off; the same specs run again all passed (749 passed, 84 skipped).

## To check

In the app, tab-focused: open a review with nothing open, draft a comment, then Submit review ▸ Request changes.
