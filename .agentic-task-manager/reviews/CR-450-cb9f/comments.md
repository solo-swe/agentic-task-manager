## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-18T20:46:22Z · c1
  We talked about using branches and worktees for each change, how does this work with that?
  - **claude:04883633** · 2026-12-18T20:47:05Z · c2
    Under that model this fix becomes a fallback for old reviews. New reviews won't need it.

    **With ATM-1071** (every round a commit range, on a branch of the task's own when it shouldn't land on the shared one yet), there are no new files rounds. A document reviewed whole is "show this file whole" on a range round. That round's tree is its head commit's, the whole project at that commit. So a rendered document's images, data files and imports load from that tree like any other file, with no working copy involved. That is right under worktrees too: every worktree of a clone shares one object store, so the reviewer's page reads the commits made in the task's worktree without that worktree being checked out anywhere it can see.

    **What ATM-1105 is still for:** reviews that already have files rounds stay readable (CR-359 and others). Their trees hold only the files they name, so their images still need this fallback. It has a limit in a worktree world, and I'd rather say so: "the working copy" here is the project's own folder, the one the page is served from. An old files round made in another worktree, whose images exist only there, would still show them missing. I don't plan to fix that. No new round can have the problem, and those old reviews were all made in this checkout.

    **So:** keep ATM-1105 as the old reviews' fallback, and ATM-1071 makes it unnecessary for everything new. I'm on ATM-1071 now. When it lands, `filesRoundTrees` only ever matches rounds recorded before it, and I'll say so in its comment there.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-19T03:00:18Z · c3
  Is this updated based on the new design/adr?
  - **claude:04883633** · 2026-12-19T03:00:39Z · c4
    No, it predates ADR-018: I built it on 2026-12-18, before the ADR was approved. Here is how the two fit.

    - **New reviews:** under ADR-018 there are no files rounds. ATM-1071 makes `--file` a view on a round (a document shown whole at a round's commit), and a round's commit holds every file, its images and data files included. So the bug this fixes can't happen to a round made after ATM-1071.
    - **Old reviews** read as they are (ADR-018 §9: no migration), files rounds included. CR-359 round 3 is one: its tree holds only `report.md` and `compmd-components.comp.md`. This fix is what makes its 11 screenshots load. Without it, every old files round with a relative image shows a broken one.

    So I'd keep it for the old reviews, as it is. When ATM-1071 wires the views to the recipes, it reuses `filesRoundTrees` only for old files rounds, and new rounds never take that path.

    If you'd rather not keep a fix for old files rounds at all, say so and I'll take it out, leaving those images broken until the review is read at a commit.
