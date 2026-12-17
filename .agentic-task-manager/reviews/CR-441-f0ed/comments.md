## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-17T18:27:19Z · c1
  Windows push taking 60s is a concern. We might want to dig deeper on that one.
  - **claude:04883633** · 2026-12-17T18:46:44Z · c9
    Dug in with git's own timing (`GIT_TRACE_PERFORMANCE`) on Windows. The minute is sidedb writing each item as a **loose git object**, then `pack-objects` reading them all back: `hash-object -w` 19.8 s, `pack-objects` 30.3 s (3.0 s with the folder excluded from Defender), against 0.44 s each on Linux. Not fsync (26 s with it off), and not file creation as such (10,000 plain files: 2 s). The same 10,000 blobs written as **one pack** (`git fast-import`) took **0.17 s instead of 29 s**. So the fix is small and sidedb's: filed as SDB-IN-1 (your c8). The report's *Measured* section has the breakdown.

## (the review) · round 1 · t2
- [x] **Hakan Serce** · 2026-12-17T18:29:22Z · c2
  Do we need to do anything on the sidedb side for undo? I think what it already has (logs, restores) provides all neded functionality, but let me know if it can/should be improved.
  - **claude:04883633** · 2026-12-17T18:46:44Z · c10
    Yes, it needs sidedb. I checked its docs: a history commit names the fields it changed but holds **no values**, and nothing reads an item **as it was at a commit**. The two restores are `revert_item` (the whole item back to a commit: it undoes every later change, another machine's concurrent one too) and `revert_to` (whole items to a past state). So atm can't undo just one change (a rename, keeping the status change after it) with what's there.

    The improvement: `Store::undo(item, commit)`, undoing that one commit and keeping later changes, in other fields and in the same text (Loro's own undo works that way); or the before and after values in each commit. I didn't file it, as you asked me to tell you first: §6 question 9 now asks whether to send it as a third inbox item, with A13 after it.
    - **Hakan Serce** · 2026-12-17T19:05:53Z · c17
      file it exlain clearly the usecase and what is needed as the api
      - **claude:04883633** · 2026-12-17T19:06:37Z · c18
        Filed as **SDB-IN-3**, "Undo one change, keeping the changes made after it".
        - **The use case,** with four examples: undo a rename, keeping a later status change; undo one edit of a description, keeping another agent's text in it; remove one wrongly added link; and an undo of a change pulled from another machine, synced like any write.
        - **Why 0.1.0 can't:** a commit names its fields but not their values, there's no read of an item at a commit, and `revert_item` undoes later changes too.
        - **The API asked for:** `Store::undo(id, commit) -> UndoReport { commit, kept_later }`. It writes the inverse of that one commit as a new commit: texts and lists the way Loro's own undo does it, scalars back unless set again later (those are reported, not overwritten), and links and deletes reversed. As a nice-to-have, `get_at(id, commit)` or before-and-after values in history.

        The design now has §6 question 9 settled this way, and A13 after SDB-IN-3.
        - **Hakan Serce** · 2026-12-17T19:16:28Z · c20
          with undo, do you also need redo, or is that an undo of undo?
          - **claude:04883633** · 2026-12-17T19:18:51Z · c21
            An undo of the undo, with no separate API. SDB-IN-3 asks that an undo be a new commit, listed in history like any other, with `UndoReport.commit` naming it. So redo is `undo(id, that_commit)`, with the same rule: it reverses only what the undo did and keeps anything written since. atm keeps the redo stack itself, the commits its own undos made, the way an editor does, and drops it once a new change is made. One thing worth adding to SDB-IN-3 when we share the findings: undoing an undo must give back the text exactly as it was (Loro's undo does), not just the field's earlier value.

## docs/sidedb-0.1-spike.md:9 · round 1 · t3
> - "ready" is computed by sidedb and can be queried;

- [ ] **Hakan Serce** · 2026-12-17T18:32:42Z · c3
  what about the sprint and project level aggregated stats, can we try if these can be derived as well, or computed in a way that they can just be searched directly?
  - **claude:04883633** · 2026-12-17T18:46:45Z · c11
    Tried both ways, in a new section 10 (10,000 tasks, five sprints of 2,000):
    - **Derived on the sprint, in CEL:** `tasks`, `done` and `open` counted from the tasks linking to it. They are right, they move when a task changes, and a query finds the sprints with `open = 0`. But every write to a task of that sprint then takes **175 ms** (340 ms on Windows) instead of 0.4 ms, as the sprint is derived again over all 2,000 tasks, a rename too.
    - **By queries, on indexed fields:** a sprint's counts by status in **1.6 ms**, the project's in **3.8 ms**, with nothing added to a write.

    So the design (§2.1, *Stats*) keeps per-task flags derived and searchable (ready, blocked, open comments), and counts many tasks by queries when read, with the task's sprint as an indexed field. A burndown would come from sidedb's event counts by day (not tried). If counting ever gets too slow, counts kept up to date as each write goes would be a sidedb feature; proposed, not filed.
    - **Hakan Serce** · 2026-12-17T19:11:20Z · c19
      this is good analysis that could help sidedb design and performance improvement. one more question before we decide how to share this with sidedb: did we try derived with incremental/streaming computations. We can fake it ourselves by adding a marker on each item and just querying not-yet-marked items while making an update, and so on. Can you try that as well? Then we can share findings and potential inmprovement ideas with sidedb. Share with me first.
      - **claude:04883633** · 2026-12-17T19:28:10Z · c22
        Tried, in three new sections (Linux only so far):

        **Section 13, counts kept as writes go**, with a `Counter` per status on the sprint, on 10,000 tasks:
        - **Eager:** the counters move in the same transaction as the status.
        - **Marker and sweep:** a write marks the task, and a later pass recounts the marked tasks.
        - **A local view:** counts moved by the change feed, never synced.

        All three stay right on one clone, and the counters read in 0.08 ms. On two clones changing the same task apart, the counters drift: both clones count the change, and counters add every replica's increments. The local view stays right, because it reads the merged task.

        **Section 15, your idea as derived data:**
        - An expression can't read its own earlier derived value (it reads only the item and its neighbors), so a derived field on the sprint can't update itself incrementally.
        - **Events can.** Each task derives an event for its status, with its sprint as the event's `what`, again only when that task changes.
        - Counts from `event_counts`: the project's in **0.84 ms**, a sprint's in 4 ms (atm groups by `what`, since a query can't filter on it).
        - Writes stay at **0.14 ms**, and the counts are right on two clones changing a task apart.

        **Section 14, the real cost**, as you said: a link alone makes a write slow. A status change takes 132 ms under a sprint of 2,000 and 13 ms under one of 200, even though the sprint derives nothing. With the sprint as an indexed field and no link, it takes 0.14 ms. sidedb derives the linked item again with all its neighbors.

        **For atm's design:** tasks name their sprint in a field, with no `in` link, and counts come from the task's side: queries, or derived events.

        **Drafted for sidedb, for you to look at first** (the report's *For sidedb*, items 4 to 7):
        - derive a neighbor again only when its kind derives something, and load its neighbors only for an expression that reads them;
        - aggregates over linking items, kept as deltas on the merged item;
        - event queries by `what`, or grouped by it;
        - a note in the docs that counters add every replica's increments.

        Not filed: tell me which to send, and whether the Windows VM should run sections 13 to 15 too.

## docs/sidedb-0.1-spike.md:75 · round 1 · t4
> | 4 | **The change feed** | A cursor taken, then another process writes a task to the same clone: `changes(after cursor)` returns it 92 to 94 ms after that process's write returned, on Linux and Windows alike (sidedb checks for other processes' writes every 100 ms). | yes |

- [x] **Hakan Serce** · 2026-12-17T18:34:50Z · c4
  we would need one for each of the agents watching reviews for instance, does this hold with that ?
  - **claude:04883633** · 2026-12-17T18:46:46Z · c12
    It holds. New section 11: 20 processes, each with its own store and a feed wait on the same database, idle 8 s, then one write. Each checks the database every 100 ms. On Windows the 20 used **0.016 s of CPU together in 3 s** (about 0.5% of one core) and **11 MB each**, and all saw the write within **96 ms** (median 23 ms). Starting all 20 took 2.1 s there. On Linux: under 10 ms of CPU each, seen in 14 to 100 ms.

## docs/sidedb-0.1-spike.md:95 · round 1 · t5
> | First push of the 10,000 | 1.2 s | **60 s** |

- [x] **Hakan Serce** · 2026-12-17T18:37:16Z · c5
  what about first pull? This is probably the more common usecase.
  - **claude:04883633** · 2026-12-17T18:46:46Z · c13
    Measured now. A new clone's first pull, opening the store included: **7.5 s for 10,000 items** on Windows (1.7 s on Linux), **1.5 s for 1,000** (0.19 s), and a later pull of one change 0.45 s (0.05 s). So this project's ~1,100 tasks on a new Windows machine: about 1.5 s. I didn't trace the pull; SDB-IN-1 says it may share the cause.

## docs/sidedb-0.1-spike.md:96 · round 1 · t6
> | Push of one change, among 10,000 | 0.24 s | **2.7 s** |

- [x] **Hakan Serce** · 2026-12-17T18:37:38Z · c6
  is it blocking or async?
  - **claude:04883633** · 2026-12-17T18:46:47Z · c14
    Blocking: sidedb has no async API and no thread of its own, so a sync holds up whoever calls it. Whether atm waits depends on where it's called: the service's watch, or `spawn_blocking` in the server, so no command or request waits. A command syncs itself (`sync_if_due`) only when no service runs, and then waits for it: about 0.8 s on Windows when a push is due. `atm sync` waits on purpose.

    Also corrected the figure: the 2.7 s was the sync right after the first push, which reads every document back. A push of one change after that takes **0.8 s** on Windows, about 30 git processes at ~20 ms each (SDB-IN-2). The report's *Measured* section now has both.

## docs/sidedb-0.1-spike.md:68 · round 1 · t7
> ## What held

- [x] **Hakan Serce** · 2026-12-17T18:38:55Z · c7
  Do we have any checks on multiple agents working on the same task, changing description, adding notes,  setting status, and merging these. How does it work?
  - **claude:04883633** · 2026-12-17T18:46:47Z · c15
    Section 3 covered two clones on a status and a description; I added section 12 for the rest:
    - **Apart, on two clones:** each adds a note, renames, edits the description and sets a status. Both notes and both edits are kept, the same on both clones. `name` and `status` come back as concurrent writes: the status goes to atm's rule (the later status wins), and the name is Loro's pick, the same on both (atm could raise it as a conflict for a person instead).
    - **At once, in one clone:** four processes (four agents) write the task 50 times each: a note, a letter in the description and a status. All **200 notes and 200 letters** are there, no write refused, 0.32 s (0.68 s on Windows). sidedb's transactions put the writes one after another (a write waits up to 5 s for another's), and the other clone gets all 200 at the next sync.

## docs/sidedb-0.1-spike.md:157 · round 1 · t8
> ## For sidedb (proposed, to file with the user's go-ahead)

- [x] **Hakan Serce** · 2026-12-17T18:43:19Z · c8
  file these to sidedb inbox
  - **claude:04883633** · 2026-12-17T18:46:48Z · c16
    Filed in sidedb's inbox, rewritten with this round's traces: **SDB-IN-1** (a push writes one pack, not a loose object per item: 57 s against 0.17 s) and **SDB-IN-2** (small pushes: don't read back what was just pushed, start fewer git processes, build the tree from the changed folders). Undo (c2) and kept counts (c3) are proposed in the report, not filed.

## docs/sidedb-0.1-spike.md:220 · round 4 · t9
> **Drafted for the user, not filed** (round 3, CR-441 c19: shared with the user first):

- [ ] **Hakan Serce** · 2026-12-17T19:46:10Z · c23
  file all
  - **claude:04883633** · 2026-12-17T19:47:05Z · c24
    Filed in sidedb's inbox, each with its use case, the spike's figures and the API asked for:
    - **SDB-IN-4:** a write derives every linked item again with all its neighbors, even when that item derives nothing (132 ms a write under a sprint of 2,000). Skip neighbors that derive nothing, and load neighbors only for expressions that read them.
    - **SDB-IN-5:** aggregates over linking items, kept incrementally (`KindSchema::aggregate`, a count or a sum with a CEL condition), computed from merged items so replicas can't double count, and indexed.
    - **SDB-IN-6:** event queries by `what` (`EventQuery::what`), or counts grouped by it, so a sprint's counts come from the index.
    - **SDB-IN-7:** a sentence in the docs that a `Counter` adds every replica's increments, so it is wrong for counts derived from item state.

    The report's *For sidedb* now lists SDB-IN-1 to SDB-IN-7.
