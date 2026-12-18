## docs/code-reviews-analysis.md:295-296 · round 1 · t1
> - **Find a review by its folder** (the folder name holds the number), and read only that one. The list and the
>   dashboard's summaries keep their cached full read (ATM-606).

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c1
  This is Review Store internal detail, we can use a different db for Store (like sidedb very soon) and there might not be any folders to talk about. So, let's clarify this discussion in two perspective: 1- what should the ReviewStore api change into, 2- what should the git/file based (current) ReviewStore implementation do differently
  - **claude:04883633** · 2026-12-18T03:09:36Z · c8
    Agreed: §3.4's proposal is now in two parts.

    1. **The `ReviewStore` API**, whatever keeps the reviews: `get_review` promises a keyed lookup; writes answer with what they changed and the review's new version; a change feed (`changes(since)`, each change naming its review and what changed) replaces `subscribe` and `stamp`; a round is a recipe, so `round_diff` goes and the diff is computed outside the store; `reviews()` becomes queries such as `waiting_on(actor)`; and every review has a version.
    2. **The folder store:** it finds a review by its folder name, caches summaries per folder, feeds the change feed from its watcher, writes recipes and not diffs, and locks one review's folder for a write.

    sidedb's store gets the API's promises from its index and feed.

## docs/code-reviews-analysis.md:413 · round 1 · t2
> ```wireframe {alt="The review page as proposed: a status bar with the decision on top, the files on the left, the diff or rendered page in the middle, the threads on the right, collapsible"}

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c2
  make both left and right sidebars closeable with a toggle button, so when needed we can get more space to the document in review
  - **claude:04883633** · 2026-12-18T03:09:37Z · c9
    Added to §3.8 and the wireframe: the files sidebar on the left and the threads sidebar on the right each close by a button in the header (and a key), so the document can take the whole width. Whether each is open is kept per review while the page is open. With the threads closed, each thread keeps its mark in the margin.

## docs/code-reviews-analysis.md:413 · round 1 · t3
> ```wireframe {alt="The review page as proposed: a status bar with the decision on top, the files on the left, the diff or rendered page in the middle, the threads on the right, collapsible"}

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c3
  a threads sidebar on the right makes sense, we can scroll or jump from doc to thread or from thread/comment to doc section indifferent way?
  - **claude:04883633** · 2026-12-18T03:09:38Z · c10
    Yes. §3.8 now has jumps both ways:
    - a click on a thread or one of its comments scrolls the document to its place and marks it for a moment (opening its file first if needed);
    - a click on a thread's mark in the margin, or on its lines, scrolls the threads sidebar to it and opens it;
    - next and previous thread (`n` and `p`) move both sides together, in the document's order;
    - a **follow** toggle keeps the threads of the part being read in view as you scroll, as Word and Google Docs place comments beside their text. I proposed it off by default, so the sidebar never moves unless asked (§7 question 9);
    - an outdated thread says so, and jumps to where it was made.

## docs/code-reviews-analysis.md:413 · round 1 · t4
> ```wireframe {alt="The review page as proposed: a status bar with the decision on top, the files on the left, the diff or rendered page in the middle, the threads on the right, collapsible"}

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c4
  also we should have basic info on top all the time, like rounds, and all (not just in diff tab)
  - **claude:04883633** · 2026-12-18T03:09:38Z · c11
    Added to §3.8 and the wireframe: the header is on every tab, not only the diff's. It shows the round shown and what it's compared with (with a menu to change both), the task, the review's state and whose turn it is, the open and resolved counts, and the decision buttons.

## docs/code-reviews-analysis.md:413 · round 1 · t5
> ```wireframe {alt="The review page as proposed: a status bar with the decision on top, the files on the left, the diff or rendered page in the middle, the threads on the right, collapsible"}

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c5
  we need a round specific description listed under the description as well
  - **claude:04883633** · 2026-12-18T03:09:39Z · c12
    Added to §3.8: each round gets its own note, listed under the review's description. Today an author can only rewrite the review's one summary, which is how this review's round 1 note was lost when I wrote round 2's.

    A round stores its note (`Round` gains `note`, `atm review round CR-7 --note-file F`). The header shows the shown round's note, and the description lists every round's, newest first, folded. §6 proposes it as a small new task (item 14), before ATM-913's page is built.

## docs/code-reviews-analysis.md:21 · round 2 · t6
> ## 1. Executive summary

- [ ] **Hakan Serce** · 2026-12-18T03:05:38Z · c6
  I think one of the big ones we are missing here is how updates (new comments, replies, new rounds, state changes) are reflected to the page. 

  One of the big issues is upcoming changes are reflected, resulting in a flicker, loss of a comment, or arbitrarily scrolling to a new part of the review, or comments arbitrarily scrolling, which are all really bad in terms of user experience. 

  What should instead happen is, if a review is being viewed right now, upcoming updates should change nothing in terms of what the current user is editing or looking at, so scroll positions and everything should stay stable. Maybe there should be a toast stating there is a new comment/reply, new round, etc, and ask for a refresh? 

  How is this handled by the existing products? Maybe that gives a better idea.
  - **claude:04883633** · 2026-12-18T03:09:39Z · c13
    Agreed, it was a big miss. It is now cause 5 in §1 and has its own section, §3.10.

    **What other tools do:**
    - **Gerrit:** a toast recommends reloading when a newer patch set arrives, and the header says "Not Current" while an older one is shown.
    - **Phabricator:** one persistent "click to reload" alert, never a second one.
    - **GitHub:** comments are live in the conversation, but a push only flags the diff tab.
    - **Bitbucket:** a popup with a reload.
    - **Crit:** keeps your place and your draft through a reload.
    - **Google Docs** is the opposite: everything is live and moves, and the editor is built around that.

    The code review tools all choose your idea: the page never changes under you; a notice says what came, and you choose when to see it.

    **Proposal:**
    - Your own actions show at once.
    - Others' updates are held behind a toast that counts them ("2 new replies · 1 comment · round 4 · Show").
    - Only the header's counts change at once, in place.
    - Show merges by ID and keeps the line at the top of the view where it was. A draft and its caret are never touched.
    - A new round never switches the view: the header says "Round 4 is in".
    - A decision by someone else shows as a banner.
    - A decision made on a stale view is refused, with the toast saying why.

    §7 question 7 asks whether a reply in a thread you aren't looking at should go in at once.
    - **Hakan Serce** · 2026-12-18T03:15:48Z · c16
      good

## docs/code-reviews-analysis.md:21 · round 2 · t7
> ## 1. Executive summary

- [ ] **Hakan Serce** · 2026-12-18T03:05:39Z · c7
  Another big miss is missing playwright tests (mocking review store and vcs behind) testing the edge cases and catching these issues.
  - **claude:04883633** · 2026-12-18T03:09:40Z · c14
    Agreed. New §3.11 proposes a Playwright suite for the review page.

    **What it runs on:** atm's own REST routes, served by a test-only binary (its own crate, never part of `atm`) on atm-lib's `MemoryRuntime`, with the memory review store and atm-vcs's `FakeRepository`. So the page, the routes and the rules run as shipped; only storage and git are replaced.

    **How it works:** the test scripts what happens next and when: another person's comment, a reply, a resolve, a new round, a decision, a refused or slow write, the feed dropping. Each lands at the worst moment (mid-typing, mid-scroll). It uses `page.clock`, so nothing waits in real time and nothing is flaky.

    **The cases:**
    - drafts surviving every kind of update;
    - nothing moving (scroll, open file, threads, sidebars);
    - the toast;
    - a new round or someone else's decision while composing;
    - comments across rounds and on ended reviews;
    - optimistic actions and refusals;
    - the jumps;
    - rounds with images, binary files and submodules;
    - two tabs on one review.

    **Order:** it comes before ATM-980 and ATM-981, so each problem is a failing test first. §6 item 11 proposes the task.

    §7 question 8 offers the lighter option: a Node fixture playing the routes, like the e2e suite's `tasksServer`. It tests a copy of the routes, though, not atm's own.
    - **Hakan Serce** · 2026-12-18T03:15:23Z · c15
      Don't run on real REST API actually. Just focus on UI via a face REST API endpoint and trigger simulated events to test the UI in an out.
      - **Hakan Serce** · 2026-12-18T03:16:02Z · c17
        face=> fake
      - **claude:04883633** · 2026-12-18T03:16:06Z · c18
        Done in §3.11: the suite tests the page alone. The e2e suite's `tasksServer` fixture gets the review routes and the change feed, played from a review fixture, and the test drives simulated events (comments, replies, rounds, decisions, refused or slow writes, the feed dropping) at the moment it chooses. There's no atm, no store and no git. The fake's answers are typed from the generated route types, so it can't drift silently. §6 item 11 and §7 question 8 (now settled) say the same.
