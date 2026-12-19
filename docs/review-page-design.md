# A simpler code review page (ATM-913)

The review page is clunky, and it isn't clear what its buttons do (Ebru, CR-279). Most people need few of them. This
design makes it **one page, diff first**: a header that is always there, the files on the left, the threads on the
right, the change in the middle. It starts from [the analysis](code-reviews-analysis.md) §3.8 and its wireframe, and
settles what the analysis left open: which controls stay, which go behind a menu, which go, and what each says it does.
The agent's side, the review's files and commands, doesn't change.

## 1. What a reviewer does, and what the page is for

A reviewer reads the change, comments on lines, answers threads, and decides. Everything on the page serves one of
those four, in that order of how often. A control that serves none of them goes. One that serves them rarely goes
behind a menu.

Three rules hold everywhere:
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
| Round picker `2 of 2` and view picker `Round 2 (whole)` | **One menu** in the header: *Round 3 of 3 · since round 2* | the two choices are one question: what am I looking at |
| *0 of 2 viewed* progress | **Files sidebar** header: *1 of 3 viewed* | it is about the files |
| Previous and next change (↑ ↓ by a file icon) | **Kept:** in the document bar, labeled *Change* ↑ ↓ | reading a long diff needs it |
| Previous and next comment (↑ ↓ by a comment icon) | **Threads sidebar:** *Previous* and *Next thread* | it is about the threads |
| Split, Unified, Final (three icons) | **One menu,** *Layout: Split* ▾, in the document bar | three icons said nothing to a new reader |
| Wrap long lines (icon) | **In that menu**, a check item | used rarely |
| Source, Rendered (two icons) | **Kept** as two labeled buttons, *Source* and *Rendered*, on documents only | a code file has only Source |
| Files tree: collapse all and expand all folders | **Kept** in the files sidebar's header | |
| *Viewed* box on each file | **Kept** | |
| Approve ▾ (Approve whole, Submit review) | **Kept** as the primary button | §4 |
| Request changes, Close review, Skip task, Reopen, Override and decide | **Request changes kept;** the rest in a **More ▾** menu | rare, and each says what it ends |
| Poke | **Kept** beside the decisions, labeled *Poke the agent*, whoever's turn it is | its tooltip says what it does |
| *Came while you had the review open* marks, *Show round N* | **The toast** and the header's round menu (§6) | one model for every update |

## 3. The page

```wireframe {alt="The review page: the header with the review's title, state and decisions, and a second row with the files toggle, the round menu, the task, the counts and the threads toggle; right under it the files on the left, the document in the middle with its bar, and the threads on the right, the About card with the description and the round's note first among them"}
window "CR-359 · Test: chart, data table, Spotify and YouTube" device=desktop:
  header:
    row justify=between:
      row:
        button "← Code Reviews"
        text "CR-359  Test: chart, data table, Spotify and YouTube" bold
        text "Waiting on you" muted
      row:
        button "Poke the agent"
        button "Request changes"
        button "Approve ▾" primary id=approve
        button "More ▾" id=more
    row justify=between:
      row:
        button "Files" id=left
        combo "Round" value="Round 3 of 3 · since round 2" id=round
        text "ATM-1017 · 2 open · 5 resolved" muted
      row:
        button "Threads" id=right
  row:
    col 220:
      section "Files" badge="1 of 3 viewed":
        tree:
          node "docs/test-reports/ATM-1017/report.md" selected
          node "docs/tests/compmd-components.comp.md"
          node "docs/security-architecture.md"
    col fill:
      row justify=between id=bar:
        row:
          button "Source"
          button "Rendered" primary
          combo "Layout" value="Split"
        row:
          text "Change" muted
          button "↑"
          button "↓"
          button "−" id=zoom
          text "100%"
          button "+"
          checkbox "Viewed"
      panel id=page:
        text "The page, a fixed width, scrolling sideways when narrower"
        image label="The report as it renders" height=170
    col 300:
      section "Threads" badge="7":
        row justify=between:
          row id=show:
            button "Open" primary
            button "All"
          toggle "Follow" off id=follow
        panel id=about:
          text "About · Test report: the chart, the data table, Spotify and YouTube embeds  More" muted
          text "Round 3: the screenshots retaken after the fix to the embed sizes" muted
          text "claude:a · decided by Hakan · dev/v4 · 3 files, +120 −14" size=small muted
        list id=threads:
          item "On the review · Hakan · Summary of new observations?" chevron
          item "report.md · line 12 · Why is the chart cut?" chevron
          item "Resolved · c8 · No guards on top of CompMD" chevron
        row justify=between:
          button "Previous thread"
          button "Next thread"
annotation "The decisions: what the reader may do now, the rare ones under More" target="more" position=bottom
annotation "What is shown: a round, and what it is compared with, in one menu" target="round" position=bottom
annotation "Each sidebar opens and closes by its button and a key, kept per review" target="left" position=bottom
annotation "The description, the shown round's note, the facts: read once, scrolled away with the threads" target="about" position=left
annotation "The document's own bar: how it is shown, the next change, zoom, Viewed" target="bar" position=top
annotation "Off: nothing moves unless a button is pressed" target="follow" position=left
annotation "Only the open threads, or all of them, one click apart" target="show" position=left
```

- **The header** is two rows, on every review, at a fixed height. The first: back to the list, the review's key and
  title, and **whose turn it is** in words (*Waiting on you*, *Waiting on claude:a*, *Approved*), then the decisions.
  The turn is a sign of where the review stands, nothing more (§1): it changes no control. The second row: the files
  toggle, the round menu, the task, the counts, the threads toggle. In the app the first row is the title bar's
  (ATM-830), as today.
- **The notes don't sit under the header** (CR-458 c3): a description there pushed the three panes down, more on the
  reviews that have most to say. They are the **About card**, first in the threads sidebar, above the threads on the
  review: the description folded to its first three lines with *More*, the shown round's note, then one line of facts.
  Like a pull request's description at the top of its conversation, it is read once and then scrolls away with the
  threads, and the change keeps the whole height. A reader who has seen it can fold it to its title line, kept per
  review.
- **Every round's note is in the round menu,** under each round's name, newest first, so choosing what to look at
  says what each round was. With the threads sidebar closed, that menu is where the notes are.
- **The middle** is the file the reader opened, or every file one after the other, as today. A file's own bar holds
  what is about that file.

## 4. The decisions

```wireframe {alt="The decision buttons and the More menu: Approve as the primary button, with its menu holding Approve with comments still open and Submit review; More holding Close review, Skip task and Override and decide, each saying what it ends"}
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
          item "Approve: the review and its task are done"
          item "Approve whole: comments still open stay, as notes"
          item "Submit review: send your 3 draft comments with a decision"
    col 300:
      section "More ▾":
        list:
          item "Close review: end it without a decision"
          item "Skip task: not to be done, the review closes with it"
          item "Override and decide: a decision the rules don't allow you, saying why"
```

- **What shows is what this reader may do now**, from the review's rules (ATM-1111): an author sees no Approve, an
  ended review shows *Reopen* in place of the decisions. A button the rules refuse isn't shown disabled: it isn't
  shown, and More says why when asked. Those rules are about who the reader is and whether the review is still open,
  never whose turn it is (§1): a reviewer may request changes, approve or comment again while the review waits on the
  agent.
- **Approve is the primary button** while it may be pressed. With drafts written on the page it reads
  *Submit review (3)*, as today.
- **Each item says what it ends**, in its label, not only its tooltip. The menu is Bits UI's (T-431).
- **Poke the agent** is there on every open review the reader doesn't author, whoever's turn it is. Its tooltip:
  *Remind the agent to look at this review*.

## 5. The threads sidebar

The threads sidebar replaces the Comments tab and the Overview's conversation. Its threads are listed **in the
document's order**: first the threads on the review as a whole, then each file's, by line.

- **Show** (CR-458 c5): a two-way toggle in the sidebar's header, *Open* | *All*, both always in sight, so one click
  switches. *Open* (the default) lists only threads still open; *All* adds the resolved ones, collapsed. It is kept per
  review.
- **A thread** shows its file and line, its first comment's first line, its reply count, and whether it waits on you.
  A click on its header opens or collapses it (ATM-984), and moves nothing else. Resolved threads start collapsed.
  *Collapse all* and *Expand all* are in the sidebar's menu.
- **Jump to its place:** a button on each thread and comment. It opens the file if needed, scrolls the document to the
  lines and marks them for a moment. An outdated thread says so, and jumps to the round it was made on.
- **Next thread** and **Previous thread** (`c` and `Shift C`, as today) open the next open thread in the document's
  order and jump both sides together.
- **Follow** (off by default): opening a thread jumps to its place, and the sidebar keeps the threads of the part being
  read in view, as comments sit beside their text in Google Docs.
- **From the document:** a thread's mark in the margin, or a click on its lines, opens it in the sidebar and scrolls the
  sidebar to it. Closed, the sidebar still leaves each thread's mark in the margin.
- **Writing:** a new comment starts on a line in the document, as today, and its box stays where it was opened. A
  comment on the review as a whole starts from *Comment on the review* at the top of the sidebar.

## 6. Updates while you read

As the analysis decided (§3.10): **a review you are looking at changes only by your hand.**

- **Your own actions** show at once.
- **Others' updates are held** behind a **toast**, at the page's bottom right, over the page, one at a time: *2 replies
  · round 4 · Show*. It stays until answered. Closed, a dot on the header's counts stays until the updates are shown.
- **A new round** never switches the view. The round menu says *Round 4 is in*, and the round shown stays.
- **A decision by someone else** (approved, changes requested, closed) is in the toast like any update. Once shown, the
  header says the new state, the decisions change to what is still possible, and a draft is kept. This replaces the
  banner under the header the analysis proposed: a banner would push the page down, and nothing may move.
- **Show** merges by ID and keeps the line at the top of the view where it was. The open file, open threads and a box
  being typed in stay.

## 7. The document: a fixed page, and zoom

```wireframe {alt="The review page with both sidebars closed: the header, then a rendered document as a fixed-width page centered, with zoom at 125%, and the threads' marks in the margin"}
window "CR-359 · both sidebars closed" device=desktop:
  header:
    row justify=between:
      row:
        button "Files"
        combo "Round" value="Round 3 of 3 · whole"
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

## 8. Keys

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

## 9. From other tools

- **GitHub:** the files and their diffs are the page, threads inline, *Viewed* boxes. Taken: one page, Viewed. Not
  taken: threads only inline, which loses the list of what is open.
- **Gerrit:** the patch set picker against a base, *Not Current* when a newer one came, `n`/`p` for the next chunk.
  Taken: one menu for the round and what it is compared with, *Round 4 is in*, `n`/`p`.
- **Critique and Crit:** the document rendered, comments in the margin, a scoring panel saying what is still needed.
  Taken: the threads beside the text with Follow, whose turn it is in words.
- **Google Docs:** comments beside their text, kept in view while reading. Taken as Follow, off by default, since a
  code review is read back and forth more than a document.

## 10. The build, as tasks

Each is a task of its own once this is approved. None needs the agent's side to change.

1. **The header on one page:** the two rows, the round menu with each round's note, the decisions with More, Poke the
   agent; the tabs go, the Overview's facts move to the header and the About card. With ATM-1115's round notes.
2. **The threads sidebar:** in place of the Comments tab and the conversation, the About card, Show, Next and Previous
   thread, Jump to its place, Follow, the margin marks. With ATM-984's collapsing.
3. **The document bar:** Layout menu with Wrap, Source and Rendered labeled, Change ↑ ↓, Viewed on the files sidebar.
4. **Both sidebars close,** by button and key, kept per review.
5. **The toast,** for every update, decisions included (ATM-981's placement).
6. **A fixed page** (ATM-983) and **zoom** (ATM-978), as they are.
7. **`?` lists the keys.**

ATM-980 (a draft survives every update) and ATM-982 (actions answer at once) are under all of these, as the analysis
orders them.

## Decided

1. **Keys for threads:** `n`/`p` stay for changes and `c`/`Shift C` for threads, as now (CR-458 c1).
2. **A decision by someone else** goes through the toast (§6), with no banner, so nothing moves (CR-458 c2).

## Questions

1. **The Overview's facts** become the About card's last line (§3). Is anything there you use often enough to keep in
   the header?
