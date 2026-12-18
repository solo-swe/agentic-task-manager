## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-18T08:10:35Z · c1
  can we go through the reported problems inthe analysis document (the table at the end) and make sure these test detect all of them.

  I don't see some basic stuff like flicker, moving diff view, lost comments, or not being ablet to create a review for files changed in a submodule here.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-18T08:30:27Z · c2
  Another issue, I just face. An existing file with a few lines of changed added in round 2 showed as if the whole thing is just added (all lines highlighted green), and when asked the agents says because I added that with --file.

  What is the issue here? Should we not allow adding with --file, or what is the correct fix?
