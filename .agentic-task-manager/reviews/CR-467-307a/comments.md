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
