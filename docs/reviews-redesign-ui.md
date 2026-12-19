# The reviews redesign's UI: the review page, comments and live reviews

What [ADR-018](adr/ADR-018-reviews-redesign.md) (the reviews redesign) shows in the dashboard. The ADR decides the
model: rounds as commits, lines owned by tasks, comments anchored by blame origin, and line annotations. This document
designs the screens that show it. References like "ADR-018 §4.8" or "C3" are to the ADR and its cases (§6).

**Simple first** (CR-453 d47): a typical review shows its diff and its comments, nothing else. Who owns each line, and
its history, are there when asked for, never in the way.

## 1. The review page

Three columns, the outer two collapsible:

- **Left: the file tree.** A toggle at its top: *This review* (the files this review's tasks changed, the default) or
  *Everything in the range* (every file the range changes, other tasks' too).
- **Middle: the diff.** No gutter beyond the line numbers and the `+` to comment. An option colors this review's lines
  and the range's other lines differently; off by default.
- **Right: the comments.**

The range picker chooses one round (what it changed since the round before), several rounds together, or the whole
review (from the baseline). The Overview's description part is as ATM-1115 made it: round 1's note (the review's
description) first, then each later round's note under it, newest first, folded. The Diffs tab shows the note of the
round picked, beside its diff.

```wireframe {alt="The review page: a file tree on the left with a This review or Everything in the range toggle, the diff in the middle with only line numbers, and the comments on the right"}
window "CR-453 · Review rounds and task branches" device=desktop:
  header:
    row justify=between:
      text "CR-453 · ATM-1071 · waiting" bold
      row:
        combo "Show" value="Round 3" options="Round 1, Round 2, Round 3, Rounds 2 to 3, The whole review" id=range
        toggle "Annotations" off id=annotations
        button "Approve" primary
  row:
    col 240:
      panel:
        row id=scope:
          radio "This review" selected group="files"
          radio "Everything in the range" group="files"
        tree:
          node "crates/atm-review/src" icon="folder":
            node "rounds.rs" selected
            node "store.rs"
          node "docs" icon="folder":
            node "adr/ADR-018-reviews-redesign.md"
    col fill:
      panel:
        text "rounds.rs" bold
        text "41 +  pub fn add_round(&mut self, commit: CommitId, note: Markdown) …"
        text "42 +      let options = DiffOptions::default();"
        text "43 +      self.rounds.push(Round { number, commit, note, at });"
    col 300:
      panel:
        text "Comments" bold
        section "rounds.rs:41" badge="c3":
          text "Hakan Serce: should the number come from the store?"
          button "Reply"
annotation "One round, a span of rounds, or the whole review" target="range" position=bottom
annotation "This review's files, or every file the range changes" target="scope" position=right
annotation "Off by default: turns on the per-line buttons (below)" target="annotations" position=bottom
```

**Annotations, when turned on.** Hovering a line shows small buttons to the left of its `+`: **CR**, **Task** and
**Comment**, each only when the line has one (ADR-018 §4.8):

- **Task:** the tasks that changed the line, newest first;
- **CR:** the reviews and rounds it went through;
- **Comment:** the comments made on it, in any review, those on an earlier version marked as such.

A click opens a small popup listing them. With one item, the click opens it at once. Each item opens in a new tab:
a task on its page, a review at its round, a comment in the review it was made in, at the comment.

```wireframe {alt="Annotations on: a hovered line shows CR, Task and Comment buttons left of the plus, and the Comment popup lists two comments from earlier reviews"}
window "CR-453 · annotations on" device=desktop:
  panel:
    row id=buttons:
      button "CR"
      button "Task"
      button "Comment"
      text "42 +      let options = DiffOptions::default();"
    section "Comments on this line" id=popup:
      list:
        item "CR-443 · c7 · Hakan Serce: is this option still needed?" chevron
        item "CR-401 · c2 · on an earlier version, changed by ATM-1080" chevron
annotation "Shown on hover, only for what the line has" target="buttons" position=top
annotation "One item opens at once; several list here, each opening in a new tab" target="popup" position=right
```

What else a line can show, in the popups and the coloring:

- **"Also changed by"**: a line both tasks changed (C3) belongs to the task that changed it last; the Task popup lists
  both.
- **Unknown lines** (C14) list the commit's short ID and author in place of a task.
- **Deleted lines** list their deleter's task the same way.
- **Renamed files** (C6) show both paths in the tree, old → new, and how alike the two are.

## 2. Comments that moved or went

```wireframe {alt="A review's comment list: a comment on its line, an outdated one with what changed it and its snippet, one on a deleted line, and one lost after a squash"}
window "CR-453 · Comments" device=desktop:
  panel:
    tabs:
      tab "Open" active badge="4"
      tab "Resolved"
    list:
      item "rounds.rs:88 · c3 · on its line" chevron
      item "rounds.rs · c9 · outdated: changed by X1 (ATM-1080)" chevron
      item "store.rs · c11 · on a deleted line (deleted by A3)" chevron
      item "ADR-018:12 · c5 · lost after a rewrite: shown with its snippet" chevron id=lost
annotation "Never dropped: its snippet and the round it was made in are kept" target="lost" position=right
```

Each chain says where it stands (ADR-018 §4.5): on its line; outdated, naming the commit and task that changed it; on
a deleted line; or lost after a rewrite. Each one opens at the round it was made in, where it shows as it was made.

## 3. Live reviews

The current working tree against a baseline commit ([live reviews](live-reviews-design.md)): no rounds, no task, no
approval.

```wireframe {alt="A live review: the baseline picker and Close in the header, the working tree's changes, and a comment on an uncommitted line marked live"}
window "Live review · agentic-task-manager" device=desktop:
  header:
    row justify=between:
      text "Live review · agentic-task-manager" bold
      row:
        combo "Baseline" value="HEAD (9f2c1a0)" options="HEAD, code-reviews-that-work, main, a commit…" id=baseline
        button "Close"
  panel:
    text "crates/atm-review/src/rounds.rs · not committed" bold
    text "+  fn reanchor_live(review: &mut LiveReview, commit: &CommitId)"
    section "Live comment" badge="live" id=live:
      text "Hakan Serce: name the commit in the error"
      text "Moves onto the commit when atm vcs commit commits this line" muted size=small
annotation "A commit; a branch picked is resolved to its commit. Changes what shows, never the anchors" target="baseline" position=bottom
annotation "Anchored to live until committed, then to the new commit" target="live" position=right
```

A change to the working tree shows as a toast; nothing moves until the reader applies it, and then their place is kept
(ATM-981's rule, as every review page).

## 4. Settings and the project

- **Project settings ▸ Workflow:** *Branches*, with *One shared branch* (the default) or *A branch per task, merged on
  approval*, each with a line on what it means and what it suits (ADR-018 §5.1). It is shown beside the review mode,
  since the two are chosen together.
- **The task's details:** with a branch per task, the task's branch and whether it is merged. With either model, the
  task's reviews and how many of its lines each round holds.
- **The Code Reviews list:** unchanged, but a review whose chains went outdated since the last visit says how many.

## 5. Not here: the repository view

A view of the project's files beside the tasks and reviews, as a code host's repository view (a tree on the left, a
file on the right), is a capability of its own, apart from reviews, and may replace the Documents tab. It is designed
later, in a backlog task of its own (CR-453 d49). Line annotations (§1) need nothing from it.
