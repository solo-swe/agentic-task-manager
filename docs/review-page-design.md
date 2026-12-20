# The review page (ATM-913, ATM-1146)

The one design of the code review page. It merges two documents (ATM-1146): ATM-913's simpler page (one page, diff
first, the header, the threads sidebar, the document bar, the toast, zoom, the keys) and the screens of
[ADR-018](adr/ADR-018-reviews-redesign.md), the reviews redesign (the files of this review or of the whole range,
comments anchored by blame origin, line annotations, live reviews, the settings). References like "ADR-018 §4.8" or
"C3" are to the ADR and its cases (§6 there).

The page was clunky, and it wasn't clear what its buttons did (Ebru, CR-279). Most people need few of them. So it is
**one page, diff first**: a header that is always there, the files on the left, the threads on the right, the change
in the middle. It starts from [the analysis](code-reviews-analysis.md) §3.8 and its wireframe, and settles which
controls stay, which go behind a menu, which go, and what each says it does. The agent's side, the review's files and
commands, doesn't change for it.

## 1. What a reviewer does, and what the page is for

A reviewer reads the change, comments on lines, answers threads, and decides. Everything on the page serves one of
those four, in that order of how often. A control that serves none of them goes. One that serves them rarely goes
behind a menu.

The rules that hold everywhere:
- **Simple first** (CR-453 d47): a typical review shows its diff and its comments, nothing else. Who owns each line,
  and its history, are there when asked for, never in the way.
- **Every control says what it does**, in its label or, for an icon, in its tooltip, with its key if it has one.
- **Nothing moves unless the reader asks** (Hakan, CR-440 c6, analysis §3.10): no scroll, no jump, no reflow, from an
  update or a click that only reads.
- **The header never changes height.** What comes and goes (the toast, a decision by someone else) sits over the
  page, never in its flow.
- **The three panes start right under the header.** Nothing sits between them and the header: the files, the change
  and the threads get the whole height of the window, on every review, however long its description.
- **Whose turn it is only tells; it never stops anyone** (Hakan, CR-458 c4). No control is hidden, disabled or refused
  because of it: a reviewer comments, replies, sends more comments after a comment and decides whatever it says, and
  the agent likewise. What a reader may do comes from their role on the review (ATM-1111: an author doesn't approve
  their own work), never from the turn.

## 2. Today, and what becomes of each control

Today the page has three tabs: **Overview** (six facts, the description, the rounds, the conversation on the review),
**Diffs** (the files, the diff and a toolbar of fifteen controls, most of them icons) and **Comments** (every thread,
filtered All, Open or Resolved).

| Today | Where it goes | Why |
|---|---|---|
| Tabs Overview, Diffs, Comments | **Gone:** one page | the diff is what is reviewed. The Overview's facts move to the header and the notes; the Comments tab becomes the threads sidebar |
| Overview's six facts (author, decided by, branch, tasks, changes, comments) | **Header:** the task, whose turn it is, the counts. **About card's last line:** author, who decides, branch, the change's size | the header keeps what the reader acts on; the rest is one line, read once |
| Description, rounds list | **About card,** first in the threads sidebar: the description, then the shown round's note (ATM-1115); every round's note in the round menu | read once, it scrolls away with the threads and never pushes the change down |
| Conversation on the review, *Comment on the review* | **Threads sidebar,** first, as *On the review* | one place for every thread |
| Round picker `2 of 2` and view picker `Round 2 (whole)` | **One menu** in the header: one round, a span of rounds, or the whole review (§3) | the two choices are one question: what am I looking at |
| *0 of 2 viewed* progress | **Files sidebar** header: *1 of 3 viewed* | it is about the files |
| Previous and next change (↑ ↓ by a file icon) | **Kept:** in the document bar, labeled *Change* ↑ ↓ | reading a long diff needs it |
| Previous and next comment (↑ ↓ by a comment icon) | **Threads sidebar:** *Previous* and *Next thread* | it is about the threads |
| Split, Unified, Final (three icons) | **One menu,** *Layout: Split* ▾, in the document bar | three icons said nothing to a new reader |
| Wrap long lines (icon) | **In that menu**, a check item | used rarely |
| Source, Rendered (two icons) | **Kept** as two labeled buttons, *Source* and *Rendered*, on documents only | a code file has only Source |
| Files tree: collapse all and expand all folders | **Kept** in the files sidebar's header | |
| *Viewed* box on each file | **Kept** | |
| Approve ▾ (Submit review) | **Kept** as the primary button; approving waits until every comment is resolved (ATM-1135) | §4 |
| Request changes, Close review, Skip task, Reopen, Override and decide | **Request changes kept;** the rest in a **More ▾** menu | rare, and each says what it ends |
| Poke | **Kept** beside the decisions, labeled *Poke the agent*, whoever's turn it is | its tooltip says what it does |
| *Came while you had the review open* marks, *Show round N* | **The toast** and the header's round menu (§7) | one model for every update |

## 3. The page

```wireframe {alt="The review page: the header with the review's title, state and decisions, and a second row with the files toggle, the round menu, the task, the counts and the threads toggle; right under it the files on the left with the This review or Everything in the range toggle, the document in the middle with its bar and the Annotations toggle, and the threads on the right, the About card first among them"}
window "CR-453 · Review rounds and task branches" device=desktop:
  header:
    row justify=between:
      row:
        button "← Code Reviews"
        text "CR-453  Review rounds and task branches" bold
        text "Waiting on you" muted
      row:
        button "Poke the agent"
        button "Request changes"
        button "Approve ▾" primary id=approve
        button "More ▾" id=more
    row justify=between:
      row:
        button "Files" id=left
        combo "Show" value="Round 3 of 3" options="Round 1, Round 2, Round 3, Rounds 2 to 3, The whole review" id=round
        text "ATM-1071 · 2 open · 5 resolved" muted
      row:
        button "Threads" id=right
  row:
    col 240:
      section "Files" badge="1 of 3 viewed":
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
      row justify=between id=bar:
        row:
          combo "Layout" value="Split"
          toggle "Annotations" off id=annotations
        row:
          text "Change" muted
          button "↑"
          button "↓"
          button "−"
          text "100%"
          button "+"
          checkbox "Viewed"
      panel:
        text "rounds.rs" bold
        text "41 +  pub fn add_round(&mut self, commit: CommitId, note: Markdown) …"
        text "42 +      let options = DiffOptions::default();"
        text "43 +      self.rounds.push(Round { number, commit, note, at });"
    col 300:
      section "Threads" badge="7":
        row justify=between:
          row id=show:
            button "Open" primary
            button "All"
          toggle "Follow" off id=follow
        panel id=about:
          text "About · Review rounds as commits, and a branch per task as a choice  More" muted
          text "Round 3: the keep refs, and the note on each round" muted
          text "claude:a · decided by Hakan · code-reviews-that-work · 6 files, +420 −95" size=small muted
        list id=threads:
          item "On the review · Hakan · Is the keep pushed?" chevron
          item "rounds.rs:41 · should the number come from the store?" chevron
          item "Resolved · c8 · Name the ref after the review" chevron
        row justify=between:
          button "Previous thread"
          button "Next thread"
annotation "The decisions: what the reader may do now, the rare ones under More" target="more" position=bottom
annotation "One round, a span of rounds, or the whole review, each with its note" target="round" position=bottom
annotation "This review's files, or every file the range changes" target="scope" position=right
annotation "Off by default: turns on the per-line buttons (§6)" target="annotations" position=bottom
annotation "The description, the shown round's note, the facts: read once, scrolled away with the threads" target="about" position=left
annotation "Off: nothing moves unless a button is pressed" target="follow" position=left
annotation "Only the open threads, or all of them, one click apart" target="show" position=left
```

- **The header** is two rows, on every review, at a fixed height. The first: back to the list, the review's key and
  title, and **whose turn it is** in words (*Waiting on you*, *Waiting on claude:a*, *Approved*), then the decisions.
  The turn is a sign of where the review stands, nothing more (§1): it changes no control. The second row: the files
  toggle, the round menu, the task, the counts, the threads toggle. In the app the first row is the title bar's
  (ATM-830), as today.
- **The round menu** chooses what is shown: one round (what it changed since the round before), several rounds
  together, or the whole review (from its baseline). Under each round's name is its note, newest first, so choosing
  what to look at says what each round was. With the threads sidebar closed, that menu is where the notes are. A new
  round never switches the view: the menu says *Round 4 is in* (§7).
- **The notes don't sit under the header** (CR-458 c3): a description there pushed the three panes down, more on the
  reviews that have most to say. They are the **About card**, first in the threads sidebar, above the threads on the
  review: the description (round 1's note) folded to its first three lines with *More*, the shown round's note, then
  one line of facts. Like a pull request's description at the top of its conversation, it is read once and then
  scrolls away with the threads, and the change keeps the whole height. A reader who has seen it can fold it to its
  title line, kept per review.
- **The files sidebar:** a toggle at its top, *This review* (the files this review's tasks changed, the default) or
  *Everything in the range* (every file the range changes, other tasks' too; ADR-018 §4.3, ATM-1129). Its header counts
  the files viewed, and holds *Collapse all* and *Expand all*. A renamed file (C6) shows both paths, old → new, and how
  alike the two are.
- **The middle** is the file the reader opened, or every file one after the other, as today. No gutter beyond the line
  numbers and the `+` to comment. A file's own bar, the **document bar**, holds what is about that file: *Source* and
  *Rendered* on documents, the *Layout* menu (Split, Unified, Final; *Wrap long lines*; *Color this review's lines*, off
  by default, which colors this review's lines and the range's other lines apart), *Annotations* (§6), *Change* ↑ ↓,
  zoom (§8) and *Viewed*.

## 4. The decisions

```wireframe {alt="The decision buttons and the More menu: Approve as the primary button, with its menu holding Submit review; More holding Close review, Skip task and Override and decide, each saying what it ends"}
window "Decisions" device=desktop:
  row justify=end:
    button "Poke the agent"
    button "Request changes"
    button "Approve ▾" primary
    button "More ▾"
  row justify=end:
    col 300:
      section "Approve ▾":
        list:
          item "Approve: the review and its task are done, once every comment is resolved"
          item "Submit review: send your 3 draft comments with a decision"
    col 300:
      section "More ▾":
        list:
          item "Close review: end it without a decision"
          item "Skip task: not to be done, the review closes with it"
          item "Override and decide: a decision the rules don't allow you, saying why"
```

- **What shows is what this reader may do now**, from the review's rules (ATM-1111), as atm answers for each
  (ATM-723: the page keeps no rule of its own). A decision the reader's role or the review's state rules out isn't
  shown: an author sees no Approve, an ended review shows *Reopen* in place of the decisions, a live review shows only
  *Close* (§9), and More says why when asked. A decision the reader may make but not yet, Approve with comments still
  open (ATM-1135), shows disabled, saying what it waits for. None of it depends on whose turn it is (§1): a reviewer may
  request changes, approve or comment again while the review waits on the agent.
- **Approve is the primary button** while it may be pressed. With drafts written on the page it reads
  *Submit review (3)*, as today.
- **Each item says what it ends**, in its label, not only its tooltip. The menu is Bits UI's (T-431).
- **Poke the agent** is there on every open review the reader doesn't author, whoever's turn it is. Its tooltip:
  *Remind the agent to look at this review*.

## 5. The threads sidebar

The threads sidebar replaces the Comments tab and the Overview's conversation. Its threads are listed **in the
document's order**: first the threads on the review as a whole, then each file's, by line.

```wireframe {alt="The threads sidebar: a comment on its line, an outdated one with what changed it, one on a deleted line, and one lost after a rewrite, shown with its snippet"}
window "CR-453 · Threads" device=desktop:
  col 320:
    section "Threads" badge="4":
      row id=show:
        button "Open" primary
        button "All"
      list:
        item "rounds.rs:88 · c3 · on its line" chevron
        item "rounds.rs · c9 · outdated: changed by X1 (ATM-1080)" chevron
        item "store.rs · c11 · on a deleted line (deleted by A3)" chevron
        item "ADR-018:12 · c5 · lost after a rewrite: shown with its snippet" chevron id=lost
annotation "Never dropped: its snippet and the round it was made in are kept" target="lost" position=right
```

- **Show** (CR-458 c5): a two-way toggle in the sidebar's header, *Open* | *All*, both always in sight, so one click
  switches. *Open* (the default) lists only threads still open; *All* adds the resolved ones, collapsed. It is kept per
  review.
- **A thread** shows its file and line, its first comment's first line, its reply count, whether it waits on you, and
  **where it stands** (ADR-018 §4.5, ATM-1130): on its line; *outdated*, naming the commit and task that changed it;
  *on a deleted line*; or *lost after a rewrite*, shown with its snippet. None is ever dropped. A click on its header
  opens or collapses it (ATM-984), and moves nothing else. Resolved threads start collapsed. *Collapse all* and
  *Expand all* are in the sidebar's menu.
- **Jump to its place:** a button on each thread and comment. It opens the file if needed, scrolls the document to the
  lines and marks them for a moment. A thread that isn't on its line jumps to the round it was made in, where it shows
  as it was made.
- **Next thread** and **Previous thread** (`c` and `Shift C`, as today) open the next open thread in the document's
  order and jump both sides together.
- **Follow** (off by default): opening a thread jumps to its place, and the sidebar keeps the threads of the part being
  read in view, as comments sit beside their text in Google Docs.
- **From the document:** a thread's mark in the margin, or a click on its lines, opens it in the sidebar and scrolls the
  sidebar to it. Closed, the sidebar still leaves each thread's mark in the margin.
- **Writing:** a new comment starts on a line in the document, as today, and its box stays where it was opened. A
  comment on the review as a whole starts from *Comment on the review* at the top of the sidebar.

## 6. Line annotations

**Off by default**, turned on by *Annotations* in the document bar (ATM-1133). Then hovering a line shows small buttons
to the left of its `+`: **CR**, **Task** and **Comment**, each only when the line has one (ADR-018 §4.8):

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

## 7. Updates while you read

As the analysis decided (§3.10): **a review you are looking at changes only by your hand.**

- **Your own actions** show at once, and so do your own comments and replies however they arrive.
- **Others' updates are held** behind an **icon beside the poke** (CR-494 c3: the bottom right was crowded), counting
  them; it shakes as more come, and pressing it shows them. Under it a **toast** of its own shade says what came (*2 new
  replies · 1 comment · 1 file changed · round 4 · Show*) and goes after five seconds, or when clicked. It counts new
  threads, replies, comments resolved, edited or gone, a live review's files changed, came or went (by their change,
  not the revision they are read at: a new tree of the same text is no update), and a new round.
- **A new round** never switches the view. *Round 4 new* is offered over the round menu, and the round shown stays. A
  page whose address names no round shows the latest once the reader presses Show.
- **A decision by someone else** (approved, changes requested, closed) moves nothing, so it shows at once (ATM-1140):
  the header says the new state, the decisions change to what is still possible, and a draft is kept. So do what the
  reader may do and their drafts. This replaces the banner under the header the analysis proposed: a banner would push
  the page down, and nothing may move.
- **Show** puts the held read on the page, which keeps the line at the top of the view where it was (ATM-576's
  anchoring). The open file, open threads and a box being typed in stay.
- **The feed dropping** says so over the page, at its bottom left, pushing nothing down.

## 8. The document: a fixed page, and zoom

```wireframe {alt="The review page with both sidebars closed: the header, then a rendered document as a fixed-width page centered, with zoom at 125%, and the threads' marks in the margin"}
window "CR-359 · both sidebars closed" device=desktop:
  header:
    row justify=between:
      row:
        button "Files"
        combo "Show" value="The whole review"
      row:
        button "Threads"
  row justify=between:
    row:
      button "Source"
      button "Rendered" primary
    row:
      button "−"
      text "125%"
      button "+"
  row:
    col fill:
      panel id=sheet:
        image label="The page at 125%, its width fixed, scrolling sideways when wider than the window" height=200
    col 40:
      text "●" id=marks
annotation "A rendered page is a sheet: it never reflows, the viewer scrolls instead (ATM-983)" target="sheet" position=top
annotation "A closed threads sidebar leaves each thread's mark in the margin" target="marks" position=left
```

- **A rendered page has a fixed width,** like a sheet of paper (ATM-983). It never reflows when the window narrows; the
  viewer scrolls sideways. This holds in the document viewer, in the diff's rendered view and in split view.
- **Zoom** (ATM-978): the rendered view scales the sheet as a whole; the source view changes the text size. *−*, the
  level (a click resets it) and *+* are in the document bar; ⌘+, ⌘− and ⌘0 work only while a viewer is open. The level
  is kept per viewer and view.

## 9. Live reviews

The current working tree against a baseline commit ([live reviews](live-reviews-design.md)): no rounds, no task, no
approval. It is the same page, with what a live review doesn't have taken out of the header.

```wireframe {alt="A live review: the baseline picker in place of the round menu and Close as its only decision, the working tree's changes, and a comment on an uncommitted line marked live"}
window "Live review · agentic-task-manager" device=desktop:
  header:
    row justify=between:
      row:
        button "← Code Reviews"
        text "Live review · agentic-task-manager" bold
      row:
        button "Close" id=close
    row justify=between:
      row:
        button "Files"
        combo "Baseline" value="HEAD (9f2c1a0)" options="HEAD, code-reviews-that-work, main, a commit…" id=baseline
        text "1 open" muted
      row:
        button "Threads"
  panel:
    text "crates/atm-review/src/rounds.rs · not committed" bold
    text "+  fn reanchor_live(review: &mut LiveReview, commit: &CommitId)"
    section "Live comment" badge="live" id=live:
      text "Hakan Serce: name the commit in the error"
      text "Moves onto the commit when atm vcs commit commits this line" muted size=small
annotation "A commit; a branch picked is resolved to its commit. Changes what shows, never the anchors" target="baseline" position=bottom
annotation "Its one decision: no Approve, no Request changes" target="close" position=bottom
annotation "Anchored to live until committed, then to the new commit" target="live" position=right
```

- **The baseline picker** takes the round menu's place: `HEAD`, a branch or a commit, each resolved to a commit and
  kept. Changing it changes what shows, never where comments are anchored.
- **Close** is its only decision (live reviews design §4, §5); there is no task to show and no turn.
- **A comment on an uncommitted line** is marked *live* until `atm vcs commit` commits the line, then anchored to that
  commit like any other (ADR-018 §4.7).
- **A change to the working tree** shows as a toast like any update (§7): nothing moves until the reader applies it,
  and then their place is kept.

## 10. Settings and the project

- **Project settings ▸ Workflow:** *Branches*, with *One shared branch* (the default) or *A branch per task, merged on
  approval*, each with a line on what it means and what it suits (ADR-018 §5.1, ATM-1132). It is shown beside the
  review mode, since the two are chosen together.
- **The task's details:** with a branch per task, the task's branch and whether it is merged. With either model, the
  task's reviews and how many of its lines each round holds.
- **The Code Reviews list:** unchanged, but a review whose chains went outdated since the last visit says how many.

## 11. Keys

| Key | Does |
|---|---|
| `n`, `p` | the next and previous change |
| `c`, `Shift C` | the next and previous thread (the sidebar's buttons) |
| `]`, `[` | the next and previous file |
| `v` | the file at the top viewed |
| `⌘F` | find in the review |
| `⌘B` | the files sidebar, open or closed (new) |
| `⌘⌥B` | the threads sidebar, open or closed (new) |
| `⌘+`, `⌘−`, `⌘0` | zoom in, out, back to 100%, in a viewer |

A key is never taken while typing in a box. `?` lists them (new).

## 12. From other tools

- **GitHub:** the files and their diffs are the page, threads inline, *Viewed* boxes. Taken: one page, Viewed. Not
  taken: threads only inline, which loses the list of what is open.
- **Gerrit:** the patch set picker against a base, *Not Current* when a newer one came, `n`/`p` for the next chunk.
  Taken: one menu for the round and what it is compared with, *Round 4 is in*, `n`/`p`.
- **Critique and Crit:** the document rendered, comments in the margin, a scoring panel saying what is still needed.
  Taken: the threads beside the text with Follow, whose turn it is in words.
- **Google Docs:** comments beside their text, kept in view while reading. Taken as Follow, off by default, since a
  code review is read back and forth more than a document.

## 13. Not here: the repository view

A view of the project's files beside the tasks and reviews, as a code host's repository view (a tree on the left, a
file on the right), is a capability of its own, apart from reviews, and may replace the Documents tab. It is designed
later, in a backlog task of its own (CR-453 d49). Line annotations (§6) need nothing from it.

## 14. The build, as tasks

None needs the agent's side to change, beyond what ADR-018's own tasks build.

| Task | Builds |
|---|---|
| ATM-1136 | the header on one page (§3): the two rows, the round menu with each round's note and its spans, the decisions with More (§4), Poke the agent; the tabs go, the Overview's facts move to the header and the About card |
| ATM-1137 | the threads sidebar (§5): the About card, Show, Next and Previous thread, Jump to its place, Follow, the margin marks, with ATM-984's collapsing |
| ATM-1138 | the document bar (§3): the Layout menu with Wrap, Source and Rendered labeled, Change ↑ ↓, Viewed on the files sidebar |
| ATM-1139 | both sidebars close, by button and key, kept per review |
| ATM-1140 | the toast for every update, decisions included (§7, ATM-981's placement) |
| ATM-1141 | a fixed page (ATM-983) and zoom (ATM-978) (§8) |
| ATM-1142 | `?` lists the keys (§11) |
| ATM-1129 | *This review* / *Everything in the range* in the files sidebar, and *Color this review's lines* (§3) |
| ATM-1130 | where each thread stands, and Jump to the round it was made in (§5) |
| ATM-1133 | line annotations (§6) |
| ATM-1123 | the live review's header: the baseline picker and Close (§9) |
| ATM-1132 | the Branches setting and the task's branch (§10) |

ATM-980 (a draft survives every update) and ATM-982 (actions answer at once) are under all of these, as the analysis
orders them.

## Decided

1. **Keys for threads:** `n`/`p` stay for changes and `c`/`Shift C` for threads, as now (CR-458 c1).
2. **A decision by someone else** goes through the toast (§7), with no banner, so nothing moves (CR-458 c2).

## Where the two documents differed (to settle in this review)

1. **Comments:** ADR-018's screens had a comments column with *Open* and *Resolved* tabs; ATM-913's threads sidebar
   has *Open* | *All*. Merged as the threads sidebar (§5), with ADR-018's statuses on each thread.
2. **Annotations:** ADR-018's screens put the toggle in the header. Merged into the document bar (§3), since it is
   about the lines shown, and the header keeps a fixed set of controls.
3. **What is shown:** ADR-018's *Show* picker (a round, a span, the whole review) and ATM-913's round menu (a round
   and what it is compared with) are one menu (§3), offering a round, a span of rounds, or the whole review.
4. **A refused decision:** ATM-913 hid every decision the rules refuse; today's page shows one disabled with why
   (ATM-723), and Approve waits on open comments (ATM-1135). Merged (§4): one ruled out by role or state is hidden;
   Approve waiting on open comments is shown disabled, saying what it waits for.

## Questions

1. **The Overview's facts** become the About card's last line (§3). Is anything there you use often enough to keep in
   the header?
