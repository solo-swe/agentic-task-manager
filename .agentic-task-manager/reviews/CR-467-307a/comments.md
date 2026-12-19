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
            - **Hakan Serce** · 2026-12-19T08:07:25Z · c7
              the new ADR has clear abstractions, I am hoping this is going to be eliminated as part of those abstractions. Please check and let me know if the leak somehow survived in that design as well.
              - **claude:04883633** · 2026-12-19T08:08:09Z · c8
                I checked [ADR-018](docs/adr/ADR-018-reviews-redesign.md) (§3's model and §4's code). **The leak survives there**, because the design never models what causes it:

                - **No drafts.** `CodeReview` holds `rounds` and `chains`, and a `Chain`'s `Comment` is always published. A reader's unpublished comments appear nowhere in the model. They come up only in §11's follow-ups (ATM-1127, ATM-980), about where a draft is placed. So a rule that has to count them would still be handed them from outside, as `also_open` is today.
                - **No decisions or rules on `CodeReview`.** It has `add_round`, `start_of` and the recipes, but no `approve` or `can`. The approval rule stays wherever it is now.
                - **No review store abstraction.** The ADR keeps reviews in the repository as today. Nothing says "a review, as one reader sees it, whatever keeps its parts".

                What would close it, in ADR-018's terms:

                1. A comment's state: published, or a draft of one reader's (`Comment { …, draft_of: Option<Actor> }`, or a `Draft` beside `Comment` on the chain). Drafts are shown only to the reader whose they are.
                2. A store trait that answers `CodeReview` for a reader, its drafts included, whatever keeps them (a state folder, another machine). Callers never join two sources.
                3. `CodeReview::approval(&self) -> Result<(), Refusal>`: every chain about the review's content has a `Resolution`, counted on the review as the reader sees it. That is the one-line rule you described, and the page's `can` and the CLI ask it.

                Shall I add these three to ADR-018 (the model, §4, and the tests table) as a new round of its review? It is still proposed, so the change is yours to accept.
                - **Hakan Serce** · 2026-12-19T08:14:49Z · c9
                  In that design a draft is no different than any other comment. It just has a flag: is_draft, that is all. No separate store.
                  - **claude:04883633** · 2026-12-19T08:15:57Z · c10
                    Then the leak is gone in that design. A draft is a comment in the review's one store, so the approval rule is one check on the review (every chain about its content resolved), and a draft's chain is open like any other. Nothing outside the review is joined in, and the e2e fixture doesn't need to restate the rule.

                    The ADR doesn't write this down yet: §3's `Comment` has no draft state, and drafts only come up in §11 (ATM-1127, ATM-980), so the next person to read it could build them apart again. I'd add, as a new round of ADR-018's review:

                    - `Comment` gets its state, as an enum rather than a bool (the repository's typed-values rule): `CommentState { Draft, Published }`. A draft is shown to its author only until it is published.
                    - `CodeReview::approval()` in §4: refused while a chain about the content has no `Resolution`, drafts counted.
                    - One line in §11: ATM-1135's `also_open` and the state folder's drafts go once the review keeps its drafts.

                    Shall I add those to ADR-018?
                    - **Hakan Serce** · 2026-12-19T08:20:17Z · c11
                      add
                      - **claude:04883633** · 2026-12-19T08:22:14Z · c12
                        Added in 9e35e8f ([ADR-018](docs/adr/ADR-018-reviews-redesign.md)):

                        - §3: `Comment` has a `state: CommentState { Draft, Published }`. A draft is a comment like any other, kept in the review with the rest and shown to its author only until it is published. There is no separate store of drafts.
                        - §4.1: `CodeReview::approval(reader)` is refused while a chain the reader can see is open, one begun by their own draft included. The page, the CLI and the route all ask it.
                        - §7: the review's chains hold their drafts among their comments.
                        - §11: task 3 (comments anchored by blame origin) moves the drafts into the review, and `approval` replaces what ATM-1135 joins in today. The cases for `approval` are in §11.1's table.
