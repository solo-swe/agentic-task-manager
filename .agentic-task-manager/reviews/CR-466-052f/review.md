+++
id = "01a28c02-38a1-71e7-9fed-c80345db052f"
number = 466
title = "One refused draft never strands the rest: checked when written, kept with its reason when sent"
status = "approved"
tasks = ["ATM-1127"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T01:54:45Z
updated = 2026-12-19T02:54:25Z
+++

One draft atm refuses no longer strands the rest (the CR-453 drafts that wouldn't send).

## What changed
- **Refused when written, where it can be.** A draft comment is checked as a comment would be when it is added: the
  round exists, lines run forwards from 1, no control character in the path, and the file is one a view of that round
  shows (any round up to it, a rename's old path too). The check is `atm_review::rules::check_anchor`, shared with
  `Reviews::comment`. So a draft on `docs/x.md` in round 13, unchanged since round 3, is now taken (it was refused only
  when sent).
- **Kept with its reason when sent.** `send_drafts` sends every draft it can, in order; one atm refuses (its comment
  gone, the review changed meanwhile) is kept with a `refusal` and the rest go on. It returns a `DraftDelivery`
  (`sent`, `kept`). Editing a draft clears its refusal.
- **The decision waits.** A decision with a draft kept is not sent: the error says "N sent, M kept as drafts, each
  with its reason: d1: …" and that the decision goes once every draft is sent or removed. Publish comments alone says
  the first half only.
- **Shown.** `atm review draft list` adds "(not sent: reason)"; the page shows "Not sent: reason" under the draft,
  and after a refused decision it reads the review again, so what was sent shows as comments.

## To check
- `crates/atm-review/src/rules.rs` `check_anchor`: is "shown by a round up to N" the rule you want for a draft on an
  earlier file? (It is what a view since round 1 shows.)
- `crates/atm-lib/src/review_requests.rs` `submit_decision`: drafts go first, the decision only with none kept.
- `dashboard/src/lib/shell/ReviewsTab.svelte` `decide`: the reload after a refusal, then the message.
- Test report with screenshots: `docs/test-reports/ATM-1127/report.md`.

Not in it: the changelog entries, which the release task writes for the sprint. The coverage gate reports 12 files
with lines missed, none of them touched here (lifecycle.rs, machine.rs, cli.rs, approvals.rs, …): they were there
before this task.
