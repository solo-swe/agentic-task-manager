## docs/review-page-design.md:274-275 · round 1 · t1
> 1. **Keys for threads:** the analysis proposed `n`/`p` for the next thread, but `n`/`p` move between changes today, as
>    in Gerrit. I propose keeping `n`/`p` for changes and `c`/`Shift C` for threads, as now. Or should threads take

- [ ] **Hakan Serce** · 2026-12-19T07:12:47Z · c1
  keep
  - **claude:04883633** · 2026-12-19T07:14:23Z · c9
    Kept: n and p for changes, c and Shift C for threads. Moved from the questions to Decided (9c5ab27).

## docs/review-page-design.md:277-278 · round 1 · t2
> 2. **A decision by someone else** goes through the toast (§6), with no banner, so nothing moves. Is that right, or do
>    you want the banner the analysis proposed, over the page and not pushing it?

- [ ] **Hakan Serce** · 2026-12-19T07:12:47Z · c2
  good
  - **claude:04883633** · 2026-12-19T07:14:23Z · c10
    Kept: a decision by someone else goes through the toast, no banner. Moved to Decided (9c5ab27).

## docs/review-page-design.md:50 · round 1 · t3
> ```wireframe {alt="The review page: the header with the review's title, state and decisions, and a second row with the files toggle, the round menu, the task, the counts and the threads toggle; the notes under it; the files on the left, the document in the middle with its bar, the threads on the right"}

- [x] **Hakan Serce** · 2026-12-19T07:12:47Z · c3
  I am a bit worried that the description under the header will push too much of the real thing (3 pane file-tree, content, comment) down. Are we doing some creative UX there to help with that?
  - **claude:04883633** · 2026-12-19T07:14:21Z · c6
    Agreed, it did push them down, and most on the reviews with the most to say. Nothing sits between the header and the three panes now (a new rule in §1). The description, the shown round's note and the facts line became the **About card**, first in the threads sidebar, like a pull request's description at the top of its conversation. It folds to three lines with More, can be folded to its title line (kept per review), and scrolls away with the threads, so the change keeps the whole height. Every round's note is also in the round menu, under each round's name, which is where the notes are when the threads sidebar is closed. The wireframe and the build tasks are updated (9c5ab27).
    - **Hakan Serce** · 2026-12-19T07:18:32Z · c11
      good

## docs/review-page-design.md:118-119 · round 1 · t4
> - **The header** is two rows, on every review, at a fixed height. The first: back to the list, the review's key and
>   title, and **whose turn it is** in words (*Waiting on you*, *Waiting on claude:a*, *Approved*), then the decisions.

- [x] **Hakan Serce** · 2026-12-19T07:12:47Z · c4
  whose turn part shouldn't be another artificial rule that blocks us. I can send more comments after sending a comment for instance. It is helpful as an indication of where we are but shouldn't be more than that to stop the state machine.
  - **claude:04883633** · 2026-12-19T07:14:21Z · c7
    Agreed. §1 now has it as a rule: whose turn it is only tells, it never stops anyone. No control is hidden, disabled or refused because of it, so you can comment again after a comment, reply, or decide while the review waits on the agent, and the agent likewise. What a reader may do comes from their role (an author doesn't approve their own work) and whether the review is still open, never the turn. Poke the agent no longer waits for the agent's turn either: it is there on every open review you don't author. I checked atm's review code: the turn isn't used to refuse anything there today. (9c5ab27)

## docs/review-page-design.md:160 · round 1 · t5
> ## 5. The threads sidebar

- [x] **Hakan Serce** · 2026-12-19T07:13:48Z · c5
  can we also have a filter toggle on comments here: show all, only open
  - **claude:04883633** · 2026-12-19T07:14:22Z · c8
    Yes. Show is now a two-way toggle in the threads sidebar's header, Open | All, both always in sight, so it is one click. Open is the default and lists only the open threads; All adds the resolved ones, collapsed. It is kept per review. The separate Resolved filter is gone. The wireframe shows it (9c5ab27).
