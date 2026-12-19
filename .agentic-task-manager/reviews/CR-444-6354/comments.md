## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T04:16:36Z · c1
  Is this following the new adr?
  - **claude:04883633** · 2026-12-19T04:16:59Z · c2
    Mostly yes. I built it on 2026-12-18, before ADR-018 was approved, so one part is a stopgap that ADR-018's tasks replace. The rest stands as it is.

    **The part ADR-018 replaces: where a comment may land.** This round widens today's anchor check: a file of any round up to the anchor's round is accepted. ADR-018 (§4.4, and its note on ATM-1020 and ATM-1111) goes further. A comment is anchored by its line's blame origin, so it is taken on any line of any file the page shows, in any round or span, and the "isn't one of the round's files" refusal goes. That is ATM-1130's work, on ATM-1071's model. Until then, this check is what keeps comments landing. `check_anchor` (ATM-1127) shares it, so both change together in ATM-1130.

    **The parts ADR-018 doesn't touch, so they hold under it:**
    - comments, replies, resolving and pokes on an ended review;
    - approve with open comments;
    - reopen, by a person or by the author's round;
    - skip from review in one step;
    - a review following its task's decision;
    - block from review.

    ADR-018 changes what a round is and how comments are anchored, not who may decide what, or when. One check: ADR-018 makes a round a commit (§4.1). "The author's round on an ended review reopens it" still reads the same there: a new round, now a new commit.

    **Not in line with ADR-018 and not changed here:** live reviews. This round leaves them as they were. The live reviews design (ATM-1123) drops their approval, which this round's "approve with open comments" doesn't reach.

    Points 4 and 5 in the summary are still open questions for you: Request changes moving the task to in progress, and the 500 for a refused reopen.
