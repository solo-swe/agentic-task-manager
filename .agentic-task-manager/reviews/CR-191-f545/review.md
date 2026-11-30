+++
id = "01a229a1-e82c-72b2-a954-676c796bf545"
number = 191
title = "ATM-787: Resolve shows at once, put back if atm refuses"
status = "approved"
tasks = ["ATM-787"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-29T23:26:46Z
updated = 2026-11-30T01:56:25Z
+++

IN-5: Resolve on a comment took a while to show.

**Where the time went.** `onresolve` went through `change()`, which waited for the PATCH and then for `load()`, a reload of the whole review page (its view and diffs worked out again by atm) before the chain changed. On a large review that's the slow part.

**Now** (`ReviewsTab.resolve`):
- the chain shows resolved, or reopened, as soon as it's clicked (`withResolved` on the page shown);
- then atm is asked, and the page reloads once it has answered, so `can.approve` and the rest follow;
- refused, the page is put back as it was and the reason shown. If a reload's answer replaced the page in the meantime, that newer page is kept (`optimistic`, `lib/reviews/page.ts`).
- Resolve no longer sets `busy`, so nothing on the page waits on it.

"Reload only what changed" isn't possible as things stand: atm serves a review page whole, with no per-chain route. The reload no longer holds up what the user sees, which was the problem.

**Tests:**
- unit (`page.test.ts`): `withResolved` changes that comment only, and leaves the page as it was for a poke or an unknown comment; `optimistic` shows the change at once, keeps it when atm takes it, puts it back when atm refuses, and keeps a newer page shown in the meantime.
- e2e: a refused Resolve is put back, saying why (atm's answer held, then a 409).
- `@timed`: Resolve shows within the 200 ms budget with atm's answer held, 35–38 ms. The fixture gained `reviewChangesHeld` for both.

Checked: `pnpm run check`, the unit tests, and the full functional e2e (644 passed). One earlier full run had the diff "+ dragged over three lines" test fail once under load; it passed 10 of 10 alone and in the next full run. It involves no Resolve.
