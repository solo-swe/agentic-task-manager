# The reviews redesign's UI: the review page, comments, live reviews and the code viewer

What [ADR-018](adr/ADR-018-reviews-redesign.md) (the reviews redesign) shows in the dashboard. The ADR decides the
model: rounds as commits, lines owned by tasks, comments anchored by blame origin, and code annotation. This document
designs the screens that show it. References like "ADR-018 §4.8" or "C3" are to the ADR and its cases (§6).

## 1. The review page

A round's diff, every line marked with its owner. A choice in the toolbar says how other tasks' lines show: annotate
(the default), color, or hide. The range picker chooses one round (what it changed since the round before), several
rounds together, or the whole review (from the baseline).

The Overview's description part is as ATM-1115 made it: round 1's note (the review's description) first, then each
later round's note under it, newest first, folded. The Diffs tab shows the note of the round picked, beside its diff.

```wireframe {alt="The review page: rounds picker and the annotate, color or hide choice in the toolbar; the diff with a gutter naming each line's task, other tasks' lines dimmed, a fold for hidden lines, and an outdated comment with its snippet"}
window "CR-453 · Review rounds and task branches" device=desktop:
  header:
    row justify=between:
      text "CR-453 · ATM-1071 · waiting" bold
      row:
        combo "Show" value="Round 3" options="Round 1, Round 2, Round 3, Rounds 2 to 3, The whole review" id=range
        combo "Other tasks' lines" value="Annotate" options="Annotate, Color, Hide" id=others
        button "Approve" primary
  row:
    col 260:
      panel:
        tree:
          node "crates/atm-review/src" icon="folder":
            node "rounds.rs · 42 lines" selected
            node "store.rs · 8 lines"
          node "docs" icon="folder":
            node "adr/ADR-018-reviews-redesign.md"
        text "2 files changed only by other tasks, not listed" muted size=small id=hidden
    col fill:
      panel:
        text "rounds.rs" bold
        row:
          text "ATM-1071" size=small
          text "+  pub fn add_round(&mut self, commit: CommitId, note: Markdown) …"
        row:
          text "ATM-1080" muted size=small id=other
          text "+  let options = DiffOptions::default();" muted
        row:
          text "ATM-1071" size=small
          text "+  self.rounds.push(Round { number, commit, note, at });"
        text "··· 12 lines of ATM-1080 ···" muted id=fold
        section "Outdated: changed by X1 (ATM-1080)" badge="c9":
          text "> let head = picked.last()" muted
          text "Hakan Serce: is this still needed once a round is a commit?"
          button "Reply"
annotation "One round, a span of rounds, or the whole review" target="range" position=bottom
annotation "How other tasks' lines show: a mark, a color per task, or folded away" target="others" position=bottom
annotation "Each line's owner: its blame origin's task" target="other" position=left
annotation "Hide folds other tasks' lines into one line that opens" target="fold" position=left
annotation "Files changed only by other tasks are left out, and counted" target="hidden" position=right
```

- **Owners** are named in a gutter (annotate), or shown as a color per task with a legend (color). With hide, a run
  of other tasks' lines folds into one line that opens on a click.
- **"Also changed by"**: a line both tasks changed (C3) shows the task that changed it last, with a mark that opens
  "also changed by ATM-1071 in A1".
- **Unknown lines** (C14) show the commit's short ID and author in place of a task.
- **Deleted lines** show their deleter's task the same way.
- **Renamed files** (C6) show both paths, old → new, and how alike the two are.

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

```wireframe {alt="A live review: the baseline picker, the working tree's changes, and a comment on an uncommitted line marked live"}
window "Live review · my worktree" device=desktop:
  header:
    row justify=between:
      text "Live review · agentic-task-manager" bold
      combo "Against" value="HEAD" options="HEAD, code-reviews-that-work, main, a commit…" id=baseline
  panel:
    text "crates/atm-review/src/rounds.rs · not committed" bold
    text "+  fn reanchor_live(review: &mut LiveReview, commit: &CommitId)"
    section "Live comment" badge="live" id=live:
      text "Hakan Serce: name the commit in the error"
      text "Moves onto the commit when atm vcs commit commits this line" muted size=small
annotation "Any branch or commit: changes what shows, never the anchors" target="baseline" position=bottom
annotation "Anchored to live until committed, then to the new commit" target="live" position=right
```

A live comment is anchored to its line in the working copy until `atm vcs commit` commits that line (ADR-018 §4.7).

## 4. Settings and the project

- **Project settings ▸ Workflow:** *Branches*, with *One shared branch* or *A branch per task, merged on approval*, each
  with a line on what it means and what it suits (ADR-018 §5.1). It is shown beside the review mode, since the two are
  chosen together.
- **The task's details:** with a branch per task, the task's branch and whether it is merged. With either model, the
  task's reviews and how many of its lines each round holds.
- **The Code Reviews list:** unchanged, but a review whose chains went outdated since the last visit says how many.

## 5. The code viewer

A file of the project at a commit (`HEAD` by default) or in the working copy, read-only, with a gutter naming each
line's task (from one blame, ADR-018 §4.8). Selecting a line or a range opens its panel: the tasks that changed it,
newest first, the review rounds it went through, and its comments, those on an earlier version marked as such. The
file's header lists its tasks and reviews, and the comments on the file or on lines since deleted. Every task, review
and comment links to its own page. It opens from a file in the document viewer, from a line of a diff, and from a
task's files.

```wireframe {alt="The code viewer: a file with a gutter naming each line's task; a selected range's panel listing its tasks, its review rounds and its comments, one on an earlier version"}
window "Code · crates/atm-review/src/rounds.rs" device=desktop:
  header:
    row justify=between:
      text "crates/atm-review/src/rounds.rs" bold
      combo "At" value="HEAD" options="HEAD, the working copy, a branch, a commit…" id=at
    text "Tasks: ATM-1071, ATM-1080, ATM-786 · Reviews: CR-453, CR-443 · 2 comments on deleted lines" muted size=small
  row:
    panel:
      text "ATM-1071  41  pub fn add_round(&mut self, commit: CommitId, note: Markdown)"
      text "ATM-1071  42      let number = self.next_round();" id=selected
      text "ATM-1080  43      let start = self.start_of(number);"
      text "ATM-786   44      if !vcs.is_ancestor(start, &commit)? {" muted
    panel:
      text "Lines 42–43" bold
      section "Tasks":
        text "ATM-1080 · 43 · 2026-12-17"
        text "ATM-1071 · 42 · 2026-12-15"
      section "Reviews":
        text "CR-453 round 6 · CR-443 round 2"
      section "Comments" badge="2":
        text "Hakan Serce: should the number come from the store?"
        text "On an earlier version, changed by ATM-1080's commit" muted size=small
        button "Open in CR-443"
annotation "Any commit, or the working copy" target="at" position=bottom
annotation "One line or a range: its tasks, reviews and comments" target="selected" position=right
```

A file whose path changed shows its history under each path it had (ADR-018 §4.5.1), and a line's panel names the
path its file had in each change.
