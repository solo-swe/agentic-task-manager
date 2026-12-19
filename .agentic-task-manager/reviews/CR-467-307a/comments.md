## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T08:00:22Z · c1
  one question: how is something this simple requiring this many changes?
  - **claude:04883633** · 2026-12-19T08:00:53Z · c2
    Fair question. The rule itself is about ten lines: the check in `submit_next` (`crates/atm-review/src/rules/table.rs`) that refuses Approve while a comment is open and names the open ones. The rest of the 32 files breaks down like this:

    - **Drafts counted as open (about 40 lines in 5 files).** The page's Approve button and a decision sent with drafts must both refuse while one of your top-level drafts would open a new comment. So the drafts go in through a new `also_open` field on the `Submit` event, which is passed through `lifecycle::can`, the page and `review_requests`. Each test that builds a `Submit` event by hand got `also_open: &[]`. That accounts for the six one-line edits in the table and lifecycle tests.
    - **Tests that encoded ATM-1111's rule (most of the diff).** ATM-1111 changed every layer's tests to expect an approval with comments open: the rules, atm-lib's decisions and lifecycle, the CLI's unit tests and suite, and the e2e specs. Each one went back to expecting the refusal, and the new drafts case was added.
    - **The e2e fixture (`helpers.ts`)** fakes atm's answers, so it carries its own copy of the rule, and that had to change too. Three e2e tests written after ATM-1111 clicked *Other decisions*, which only shows while Approve is allowed, so they now go through *Submit review*.
    - **Docs and the test report:** `docs/agent/reviews.md`, `states.md`, the API table, the review page design, and the screenshots.

    So the change itself is small, but the rule is tested at every layer, and the e2e fixture keeps a second copy of it. If you'd like that copy gone (the fixture asking for `can` instead of working it out), I can propose a task for it.
    - **Hakan Serce** · 2026-12-19T08:03:46Z · c3
      I think we have a leaky abstraction or something here. I am hoping the new ADR and related abstractions will fix it. I would expect this to be as simple as if (cr.comments().filter(|c| c.closed && ... ).count() == 0) or something like this. Anything more complex than this is questionable.
      - **claude:04883633** · 2026-12-19T08:04:03Z · c4
        Agreed, it leaks in two places.

        1. **Drafts sit outside the review.** They are kept in your state folder, not on the review, so the rule can't just ask the review. It has to be handed "the comments, plus the drafts about to be sent" as two inputs, through the `Submit` event and every layer that builds one. If a draft were a comment of the review that isn't published yet, the check would be what you wrote: approving the review as it would be once sent, `review.comments().all(|c| c.resolved)`. Nothing would be threaded through.
        2. **The rule is restated instead of asked.** The e2e fixture works it out again, and each layer's tests repeat it. With a single `can` that every layer asks, a change to the rule would touch the rule and its own tests only.

        ADR-018's model is the place to fix the first one: drafts as unpublished comments of the review. Should I add it to ADR-018's open points, or propose it as a task?
        - **Hakan Serce** · 2026-12-19T08:05:52Z · c5
          who cares where they sit, they can live in another computer for the sake of it, it shouldn't be important for us at all. That is, if we have the correct CR abstraction, and behind that a review store abstraction in place.
          - **claude:04883633** · 2026-12-19T08:06:11Z · c6
            Agreed, where drafts are kept should be the store's business. What's missing is the abstraction: today the page reads the review from one store and the drafts from another, then joins them by hand in every caller (the page's `can`, the decision sent with drafts). With a code review abstraction that holds a reader's unpublished comments, whichever store keeps them, the rule asks only the review, and the thing that leaked here goes away. I'll take that as an input for ADR-018's code review abstraction and leave ATM-1135 as it is.
