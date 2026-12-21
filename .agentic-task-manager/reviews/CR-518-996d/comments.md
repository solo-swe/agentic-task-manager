## docs/inbox-as-tasks-design.md:125-126 · round 1 · t1
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:125 -->
> - **comments** of three kinds: a note, a question, an answer to a question (`answers`), each with its id, who and when,
>   Markdown up to 20,000 characters, and `from_project` when another project's agent wrote it;

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c1
  this can actually become a section in Task Details UI. Insted of "invented" questions, answers, we can get a regular thread on a communication section of tasks (similar to CRs conversation threads). And notes can be actually notes, flat as today, no replies, etc.
  - **claude:04883633** · 2026-12-20T23:31:28Z · c14
    Done in §4.1: two sections in every task's details. **Notes** stay a flat list (no replies), and a **Conversation** of threads, as a code review's chains without the code anchor: a first comment and its replies, open until resolved. The inbox's question and answer kinds go: a question is a comment, answered by a reply. "Waiting on you" is derived from an open thread whose last comment isn't the requester's. Migration turns each old question into a thread and its answers into replies (§7).
    - **Hakan Serce** · 2026-12-20T23:55:52Z · c27
      "last comment isn't requester's" might be too vague of a definition, and would create a lot of unnecessary overhead for the user. Maybe threads has a checkbox called "Issue", and a comment marked as Issue needs to be resolved? Does this work, is there any precedence?
      - **claude:04883633** · 2026-12-20T23:56:57Z · c28
        Agreed, and yes, there's precedent (now Appendix A.3):
        - **Gerrit:** every comment has a *Resolved* box, and a thread's state is its latest comment's. *Done* and *Ack* are replies with the box ticked, and projects can refuse to submit with unresolved comments.
        - **GitLab:** a plain comment vs. a thread that can be resolved.
        - **Bitbucket:** tasks attached to comments, with a merge check that requires them resolved.
        - **Conventional Comments:** labels (*issue*, *question*, *suggestion*) plus a *blocking* decoration.

        §4.1 now has an **Issue** box when starting a thread (a reply can tick or untick it, the latest counting, as Gerrit does). A discussion asks nothing of anyone. An open issue started by someone else waits on the requester. One the requester started shows as open on the card, for no one in particular. Only issues make anyone wait. Migration turns old questions into issue threads, resolved where answered. `atm task comment` gets `--issue`.
        - **Hakan Serce** · 2026-12-21T00:27:36Z · c34
          good

## docs/inbox-as-tasks-design.md:87 · round 1 · t2
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:87 -->
> ### 2.3 Where a collection lives

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c2
  the collection model is good, let's stretch it a bit by considering things like JIRA, GH Issues, and other tools, and challenge the approach.
  - **claude:04883633** · 2026-12-20T23:31:39Z · c15
    Added §2.4 and Appendix A (Jira, GitHub Issues, Linear, Plane, Azure DevOps, Todoist). Four shapes: a separate entity (today, GitHub Discussions), a triage status in the one set (Linear's Triage, Plane's Intake), a type with its own workflow in one numbering (Jira work types), and a container with its own key, numbers and workflow (Jira spaces, Linear teams, Todoist's Inbox project). The strongest challenger is Linear's triage status: simpler, but there an accepted item becomes the task itself, while our triage makes several tasks of one item and keeps the ATM-IN names, and every rule would ask "is it in triage?", the check we want gone. So I kept collections, and took from the others: the inbox out of the tasks' views by default, duplicate as a linked resolution, links read from both ends (Jira's split), the global quick add (Todoist).
    - **Hakan Serce** · 2026-12-21T00:20:14Z · c29
      ok

## docs/inbox-as-tasks-design.md:135 · round 1 · t3
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:135 -->
> ### 4.2 `became`: a task resolved into others

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c3
  is this going to be another task relation type?
  - **claude:04883633** · 2026-12-20T23:31:39Z · c16
    No longer. §4.2 now drops `became`: tasks already store `from` (the items they were made from), so an item's tasks are read from it, as Jira's split to / split from is one link read from both ends. `from` widens to task references, so a task split later uses the same link. The relations stay four: dependencies, related, duplicate_of, from.
    - **Hakan Serce** · 2026-12-21T00:21:08Z · c30
      ok

## docs/inbox-as-tasks-design.md:184-185 · round 1 · t4
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:184 -->
> - **Task editing, built once for both collections:** the details get an Edit mode for the name, the description (a
>   Markdown editor with CompMD's preview), labels, priority and type (where the collection has them), dependencies,

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c4
  This is good. With this we can actually start giving ATM editing capabilities.
  - **claude:04883633** · 2026-12-20T23:31:39Z · c17
    Agreed. §5 now says so: the Edit mode is atm's first task editing in the dashboard, and what later editing builds on (build task 4).
    - **Hakan Serce** · 2026-12-21T00:21:32Z · c31
      good

## docs/inbox-as-tasks-design.md:196-197 · round 1 · t5
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:196 -->
> - **`atm inbox …` stays, as names for those commands:** `add`, `edit`, `list`, `show`, `discard`, `inject`,
>   `restore`, `reply`. The triage skill, `docs/agent/` and people keep the words they know; each is a line that calls

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c5
  These can staty as wrappers around --collection inbox commands
  - **claude:04883633** · 2026-12-20T23:31:40Z · c18
    Yes, §6 now says it that way: each `atm inbox …` command wraps the task command with `--collection inbox` (`atm inbox list` is `atm task list --collection inbox`), with no rule of its own. `atm inbox reply` wraps the new `atm task comment`.

## docs/inbox-as-tasks-design.md:213-214 · round 1 · t6
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:213 -->
> - **What goes:** `atm-common`'s `inbox` module (`InboxItem`, the record and view types, about 870 lines), atm-db's
>   inbox merge driver (`inbox_merge.rs`, 420), `Store::inbox` and `ChangeData`'s inbox copies, atm-lib's `inbox.rs` as

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c6
  good, this is the kind of repetition we should avoid
  - **claude:04883633** · 2026-12-20T23:31:52Z · c26
    Agreed: §7 lists what goes, and the conversation, `from` and the wrappers keep it from coming back.

## docs/inbox-as-tasks-design.md:258-259 · round 1 · t7
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:258 -->
> 1. **The name `collection`.** Alternatives: *board*, *list*, *space*. A concrete noun is needed (AGENTS.md); *board*
>    is a view, *list* is overloaded in atm. Proposed: `collection`.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c7
  check existing software and give me a recommendation. Also, we should make the existing software analysis in general and appendix of this document.
  - **claude:04883633** · 2026-12-20T23:31:40Z · c19
    Appendix A is the analysis (A.1 a table per tool, A.2 what it means here), with sources. Recommendation, §11 point 1: keep `collection`. The other tools' words are taken in atm or mean something else: project (atm's whole), Jira's space (a container of everything), Linear's team (people), list and board (atm's views), work item type (Azure, a type in one numbering, not its own key and numbers). Collection is a concrete noun no tool uses for a different idea.

## docs/inbox-as-tasks-design.md:260-261 · round 1 · t8
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:260 -->
> 2. **An item's name:** set from the text's first line when it is added, editable (proposed), or no name, the card
>    showing the first line as today.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c8
  ok
  - **claude:04883633** · 2026-12-20T23:31:40Z · c20
    Recorded in §11 as decided.

## docs/inbox-as-tasks-design.md:262 · round 1 · t9
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:262 -->
> 3. **The thread on every task** (proposed), or on inbox items only.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c9
  See my other comment. Also check existing software. I think it makes sense to have Notes (flat list, and I think we can get rid of the character limit or make it really high), and a Communication section (thread).
  - **claude:04883633** · 2026-12-20T23:31:41Z · c21
    Done, §4.1: Notes a flat list with the limit raised from 500 to 20,000 characters (as a description's and a comment's), and a Conversation section of threads. The tools agree (Appendix A.2): talk is threads, records a flat list, and no tool has a question and answer protocol of its own. 20,000 is the proposal in §11 point 3, if you'd rather have no limit.
    - **Hakan Serce** · 2026-12-21T00:26:13Z · c32
      see my other comment on issue checkbox on comments
      - **claude:04883633** · 2026-12-21T00:26:23Z · c33
        Done in round 3: §4.1 now has the Issue box (c28 on the thread above), and §11 point 2 says it.

## docs/inbox-as-tasks-design.md:263 · round 1 · t10
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:263 -->
> 4. **`json-git` files:** `inbox.json` keeps its name as a task file (proposed), or a folder per collection.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c10
  inbox.json is good
  - **claude:04883633** · 2026-12-20T23:31:41Z · c22
    Recorded in §11 as decided.

## docs/inbox-as-tasks-design.md:264-265 · round 1 · t11
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:264 -->
> 5. **Mixed atm versions:** the version bump makes an older atm refuse the new inbox files, so a project's machines
>    upgrade together once (proposed), or a release that reads both shapes first.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c11
  refusing is good enough
  - **claude:04883633** · 2026-12-20T23:31:41Z · c23
    Recorded in §11 as decided.

## docs/inbox-as-tasks-design.md:266 · round 1 · t12
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:266 -->
> 6. **The quick-add box on the Tasks board too,** or the inbox only for now (proposed).

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c12
  No, not in task board, but we can have a shortcut to quickly add an item to inbox. And we can even make this global, meaning ATM can quickly open a dialog on a shortcut where we can choose a project (stays as the last one used), and we can start typing right away.
  - **claude:04883633** · 2026-12-20T23:31:42Z · c24
    Added as §5.1, the quick add, with a wireframe: a key opens it on any dashboard page, and in the app a system-wide shortcut opens it over whatever has the focus. The project picker remembers the last one used, the text box has the focus so typing starts at once, Enter adds and closes, Esc closes. It adds through the inbox's own route, so nothing new is allowed. The app's global shortcut needs Tauri's global-shortcut plugin, a new dependency for you to approve when its task (build task 6) starts. No box on the Tasks board.

## docs/inbox-as-tasks-design.md:267 · round 1 · t13
<!-- origin 59fa642cce2eedc8aa50caaac4894971aa73d5a4 docs/inbox-as-tasks-design.md:267 -->
> 7. **ATM-1164:** rewritten as the inbox collection on sidedb (proposed), or folded into ATM-1081.

- [x] **Hakan Serce** · 2026-12-20T22:29:14Z · c13
  yes
  - **claude:04883633** · 2026-12-20T23:31:42Z · c25
    Recorded in §11 as decided.
