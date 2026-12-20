+++
id = "01a2885a-fc4a-747d-8e1e-7a26afc4a871"
number = 445
title = "An approval counts until a new commit on the task"
status = "approved"
tasks = ["ATM-1112"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T08:53:13Z
updated = 2026-12-19T04:10:42Z
+++

An approval now counts until a new commit lands on the task (GitHub's stale-approval rule), so CMD-639 and CMD-697 just work.

## What changed
- `atm-lib` `reviews/approvals.rs`: `approval_of` — the task's latest review, if approved, is **current** while what it reviewed still holds: a range or own-commits round holds the task's recorded commit (none recorded counts as held); a working-copy or files round's diff is unchanged. Otherwise **stale**. A later review not approved takes the earlier approval's place.
- `apply_approval`, before `done`: a current approval on a task in progress (or in to do, for a person: CMD-639) puts it in review and approves it, the note naming the review (`T-1: approved in CR-1`). A stale one on a task still approved in review refuses its agent: add a round.
- `atm-cli` `task state … done`: the live approval first, as before, then this.
- **The table changes**: `review` now moves from to do too, **a person's only** (an agent is refused: "start it first"). That is what lets Hakan's done reach a task whose claim was given back. `docs/agent/states.md` says so.
- Skills (`atm-do-task` Step 7b, `atm-loop-tasks` step 6): an approved task with nothing left is done **straight from approved**, never taken back to in progress first; work left for another task goes there; the approval counts until a commit lands on it. `atm docs states` has the rule.

## Tests
- Unit: `reviews/approvals/tests.rs` (range: head, inside, short SHA, none recorded, later = stale; own commits; working copy and files changed vs not; latest review only; apply from in progress, a person's and an agent's to do, already approved, stale in progress; the stale refusal for an agent, none for a person); `state/tests.rs` (review from to do: person yes, agent no; the table row); `lifecycle/tests.rs` updated.
- CLI: `tests/scripts/reviews/approvals.test.mjs` — done straight from approved; **CMD-697** (back to in progress, then done); **CMD-639** (back to to do, Hakan's done); a commit while in progress needs a new round; still in review, a commit since: refused, then a round and a re-approval; a later review sent back overrides. `scenarios/review.json`: the person's to-do move, and the agent's refusal.
- Skills check: `skills.test.ts` holds the new text.

## To check
- Is a person's `in_review` from to do acceptable in general (it was refused before)? The narrower alternative is to prepend a `start` in `apply_approval` only.
- A stale approval on a task **in progress** moves nothing: done is then refused by the review mode, the same message as with no review. Should it name the stale review instead?
- **Skills changed: the agent sandbox must run before the release PR.**
