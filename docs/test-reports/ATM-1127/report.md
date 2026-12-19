# ATM-1127: one refused draft never strands the rest

Tested on Linux, in Chromium against the build (`pnpm run build:page`), at 1280 × 720, on the e2e fixture's CR-2
(round 3 shows `src/a.rs`). atm's answer is played by the fixture, word for word as atm now writes it.

## What was wrong

Drafts were sent one by one, and the first one atm refused stopped the sending: the drafts after it were never sent,
the decision wasn't either, and the page kept saying "your draft d30 wasn't sent (0 sent before it): …". A draft on
a file the round shows was taken when written and refused when sent, as atm checked only the round's own files; and
nothing on the page said which draft it was or why.

## Steps and results

1. CR-2 has two drafts on `src/a.rs`, d1 on line 2 and d2 on line 4. Open Other decisions and choose Comment. atm
   sends d2, keeps d1 with its reason, and holds the decision back.
2. The page reads the review again, and shows:
   - the message across the page: **1 sent, 1 kept as drafts, each with its reason**, the reason, and that the
     decision goes once every draft is sent or removed;
   - d2 as a **comment** on line 4;
   - d1 still a **draft** on line 2, with its reason under its text (**Not sent: …**), and Edit and Remove beside
     it; the drafts count is down to 1.

   ![The page after Comment: the message, d1 kept with its reason, d2 sent](kept-draft-page.png)

   ![The kept draft, with its reason](kept-draft.png)

3. Edit d1: the reason is hidden while it is edited, and saved, the draft carries none until it is sent again.

In the CLI, `atm review draft list CR-2` lists a kept draft with `(not sent: <its reason>)` after its text.

## Checks

- Unit (Rust):
  - `atm-review` `rules::check_anchor`: a round the review hasn't, lines not forwards from 1, a control character in
    the path, and a file no round up to the one named shows (a renamed file's old path is shown);
  - `review_drafts`: a draft on a file no view of its round shows is refused when written, writing nothing; one
    refused when sent is kept with its reason and the rest are sent; sent again unchanged it is refused again, and
    changed it loses its reason;
  - `review_requests`: for Approve, Request changes and Comment, a refused draft holds the decision but not the other
    drafts; Publish comments alone keeps it and says so, with nothing about a decision;
  - `atm-common` `review_draft`: a refusal is written only when there is one, and a drafts file from before reads
    without it.
- Integration (Rust, `review_drafts::integration_tests`): the same on a review in a folder, refused when written or
  kept when sent, and a decision waiting while a draft is refused.
- Unit (dashboard): `drafts.test.ts` (a comment's and a reply's reason carried, none when there is none) and
  `ChainBox.component.test.ts` (the reason shown under a draft, hidden while it is edited, never on another).
- e2e: `reviews.spec.ts`, *a refused draft stays with its reason while the others are sent*. It fails with the page's
  old handling (no reading again after a refusal).

  The whole functional suite passes (788). The screenshots run in Docker, in CI.
