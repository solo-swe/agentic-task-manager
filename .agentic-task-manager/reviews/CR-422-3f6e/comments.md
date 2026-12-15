## docs/item-store-spike.md:1 · round 1 · t1
> # Spike: Loro carries the item store (ATM-1065)

- [x] **Hakan Serce** · 2026-12-15T16:48:00Z · c1
  Can you add a section before what hel to describe what is tried wtih a diagram showing involved components and a quick description. What did we do weith sqlite for instance? how did we use Loro?
  - **claude:04883633** · 2026-12-15T16:48:43Z · c2
    Done: I added a section, *What it tried*, before *What held*.

    **The diagram** shows the parts in each half of the spike:
    - **The checks:** two replicas, each a LoroDoc, syncing both ways, and the step that finds concurrent writes.
    - **The measurements:** 10,000 documents, the SQLite file with its three tables, the queries, and the other replica.

    **How it used Loro:**
    - Each item is one LoroDoc, with a `fields` map and a `description` text.
    - Data moves between replicas as Loro snapshots, updates and shallow snapshots.
    - Concurrent writes are found by reading Loro's history as JSON: each side's changes since the two last agreed, and the map keys they wrote.

    **How it used SQLite:**
    - It is one file with three tables:
      - `items`: each item's snapshot and version;
      - `fields`: the indexed fields;
      - `search`: full-text search over title and description, using FTS5.
    - Lists and filters are SQL queries on the index and never open a document.
    - Each write saves an item's snapshot and its index rows in one transaction.

    The spike uses no git and no network: the other replica is a document in the same process.

## docs/item-store-spike.md:55 · round 2 · t2
> **How it used SQLite.** One file, as §4.1's option C proposes, with three tables:

- [x] **Hakan Serce** · 2026-12-15T17:00:45Z · c3
  can you tell me more about this file? Is it a ref, is it visible in working folder to the user or agents? is it authoritative or computed from refs?
  - **claude:04883633** · 2026-12-15T17:01:10Z · c4
    In the spike, it was only a temporary file, deleted when the program ended. In the design (§4.1, option C), it is `.git/atm/items.sqlite`:

    - **It isn't a ref, and it isn't in the working folder.** It sits in the clone's common git folder, which every worktree shares. `git status` never shows it and it is never committed. A person or an agent sees it only by looking inside `.git`, and only atm reads and writes it.
    - **It isn't authoritative: the ref `refs/atm/data` is.** The file is a local cache of the ref:
      - the documents, plus any changes not yet committed to the local ref;
      - the index, which is always computed (fields, links, full-text search, derived data).

      Each write commits to the local ref right after its SQLite transaction. So the file can always be rebuilt from the ref: if you delete it, the next command builds it again.
    - **Outside git** (another application using the crate), there is no ref, and the file is the replica itself.

    I've added a paragraph saying this under "How it used SQLite" (round 3).

## docs/item-store-spike.md:154 · round 3 · t3
> ## The spike's code

- [x] **Hakan Serce** · 2026-12-15T17:04:30Z · c5
  keep the spike code in a spikes/ folder
  - **claude:04883633** · 2026-12-15T17:06:21Z · c7
    Done. The spike's code is now kept, exactly as it ran, in `spikes/loro-item-store/`:
    - `src/main.rs`, `Cargo.toml`, and `Cargo.lock`, which keeps loro 1.21.1 and rusqlite 0.44 pinned;
    - a README that says how to run it;
    - a `.gitignore` for its `target/` folder.

    It has a workspace of its own, so atm's `cargo build` and CI never build it. I ran it again from there and got the same results: all five checks pass, and the 10,000-item figures match.

    I also updated the report's "The spike's code" section, and AGENTS.md's layout now lists `spikes/`. The repository checks pass.

## docs/item-store-spike.md:139 · round 3 · t4
> - **The git transport:** the cost of writing blobs, trees and commits for a sync, and of git's tree diff. That's

- [x] **Hakan Serce** · 2026-12-15T17:05:06Z · c6
  is this coming next? new task or using another round for the same task/cr?
  - **claude:04883633** · 2026-12-15T17:06:22Z · c8
    It doesn't need a new round of this review or a new task here.

    - **Where it's planned:** the git transport is step 4 of the design's plan (§9). ATM-1066 creates the item store's own repository, and it already plans the crate's core (step 3) and both transports, the folder one and the git one, as that repository's own work.
    - **When it's measured:** the transport's costs (writing blobs, trees and commits, and git's tree diff) get measured when it's built there.

    The report called this step 3 and called the crate's first tests step 2. Both numbers were off by one. I've fixed them, and the line now names ATM-1066 (round 4).

## docs/item-store-spike.md:1 · round 4 · t5
> # Spike: Loro carries the item store (ATM-1065)

- [x] **Hakan Serce** · 2026-12-15T17:17:36Z · c9
  Based on spikes findings we need to now show a detailed plan of the tasks to be created. You can update the design doc and add to the CR as appropriate
  - **claude:04883633** · 2026-12-15T17:19:17Z · c10
    Done. The design's §9 (`docs/git-ref-store-design.md`) is now the detailed plan, and round 5 adds the design to this review alongside the report. No tasks are created until you approve it.

    - **§9.1 What the spike changed:** each finding, mapped to the task it lands in.
      - Concurrent writes are found from Loro's history (S5).
      - Which value Loro keeps is arbitrary, so atm's rules decide (S6, A4).
      - Trimming happens only behind every replica's version (S7).
      - Each blob is checked before it is imported (S5, S9).
      - Whether the search index keeps its own copy of the text gets measured (S4).
      - The git transport and Windows are measured when they're built (S10, S1).
    - **§9.2 The item store's repository: S1 to S11.**
      - S1, the repository's skeleton, is ATM-1066's own work. S2 to S5 build the core in order: items and their documents, the local SQLite store, the index, then sync with the folder transport.
      - The rest come after S5: derived data, trimming, the encoding fixtures, fuzzing and the git-ref transport. S11 is version 0.1 on crates.io, with your approval.
      - Each task says what it is and when it's done. The spike's five checks are the first tests.
      - These tasks go into that repository's task list once ATM-1066 has created it.
    - **§9.3 atm's tasks: A1 to A12.** A1, the ADR (ADR-017), and A2, closing the JSON store's leaks (four tasks with no behavior change), can start now. The rest need the crate's 0.1:
      - the task store on items;
      - `atm sync` and the merge rules;
      - the archive commands mapped;
      - reviews, then claims, on items;
      - `atm db convert`, both ways;
      - the dashboard;
      - the skills and the agent sandbox;
      - security;
      - the benchmark, and your decision on the default.
    - **§9.4 The order:** a dependency graph of all of them.
    - **§9.5 What's yours to decide:**
      - the crate's name;
      - §10's questions 2 to 7, settled in the ADR (the plan follows each one's recommendation);
      - the default for new projects.

    **One change to existing tasks:** ATM-1067 planned these atm tasks, so this plan replaces it. I propose skipping ATM-1067 once the plan is approved.

## docs/git-ref-store-design.md:1 · round 5 · t6
> # Design: an item store, synced with Loro over git, for atm's tasks, reviews and claims (ATM-1061)

- [x] **Hakan Serce** · 2026-12-15T17:46:49Z · c11
  Let's call this database sidedb moving forward
  - **claude:04883633** · 2026-12-15T17:48:28Z · c12
    Done. The store is now **sidedb** throughout, and the change is in round 6.

    - **The design:**
      - The title, the summary, its diagram, §4's export command (`sidedb export`), §5's heading, the plan (§9.2 is now `solo-swe/sidedb`'s tasks) and the ADR's list all use the name.
      - §10's first question now reads as settled.
      - "Item" stays as the data model's word: sidedb stores items.
    - **The report and the spike's README:** both now say sidedb. The report's pointers now name the plan's tasks (S10, and S2, S5, S7 and S9).
    - **ATM-1066:** its description now names `solo-swe/sidedb` and S1 to S11.
    - **Availability today:** the name is free on crates.io, and solo-swe has no `sidedb` repository. Two small personal GitHub repositories use the name, `Viesha/sidedb` (last changed 2022) and `Parkchansik/sideDb` (2023). I've noted both in §10.

    I kept the file names as they are (`docs/item-store-spike.md`, `docs/git-ref-store-design.md`, `spikes/loro-item-store/`), so links to them still work. I can rename them if you'd like.

## docs/git-ref-store-design.md:371 · round 6 · t7
> - **The review store:** `ReviewStore` reads and writes a review's folder of files. Its comments and decisions move into

- [x] **Hakan Serce** · 2026-12-15T17:54:19Z · c13
  why not move everything there? Give me a comparison before making any changes to the design
  - **claude:04883633** · 2026-12-15T17:55:08Z · c14
    You're right to question it: §5.1 keeps each round's diff as a file in the review's folder, and that's the one part of atm's data still left in the working tree. Here's a comparison. I haven't changed the design.

    **What's at stake, measured in this repository today:** about 420 review folders with about 600 round diffs, 41 MB on disk. No diff is over 1 MB; the largest are around 230 to 290 KB. Every round also costs a commit of its folder (the `chore: CR-… round N` commits), and that commit carries a diff of the diff.

    | | A. Rounds stay files (§5.1 now) | B. Everything in sidedb, the diff inside the round's Loro document | C. Everything in sidedb, the diff as an attachment (recommended) |
    |---|---|---|---|
    | What a round is | `rounds/N.diff` and `rounds/N.json` in the working tree; the review item names them | a `round` item whose diff is a field of its document | a `round` item, plus its diff stored by its hash beside the documents: a blob on the ref, a row in the SQLite file. The item holds the hash and size |
    | Task data in the working tree (ATM-IN-56's goal) | stays: one folder per review | none | none |
    | Commits for reviews | a commit per round, as now | none: rounds sync with the data ref | none |
    | Merging | never needed (written once), but the folder can still conflict in a git merge | Loro merges what is never edited concurrently, which buys nothing | none needed: a hash names one content, so two sides can't disagree |
    | Size | as now; git deltas the diffs | about twice the diff: once in the document's state, once in its history; as Loro text, far more | the diff once; git compresses and deltas the blobs |
    | Within sidedb's limits | n/a | a 290 KB diff fits the 1 MB trimming threshold and §6.4's caps, but several rounds of a large change push a document over them | outside documents, so no effect on trimming or document caps; its own cap per attachment |
    | Loading a review | reads files | loads a large document even for its comments | the review's items load small; a diff is read only when it's shown |
    | Rounds trimmed later | by deleting files | trimming history doesn't shrink a diff in the current state | an old, decided review's attachments can be dropped by rule (§4.2's spirit), the item keeping the hash |
    | New work | none | none in sidedb; A6 grows | **sidedb gains attachments**: a store and both transports carry immutable blobs by hash (one more task, S12, after S5 and S10); A6 moves rounds too |
    | Readable without atm | a file you can open | Loro | `git cat-file` on the blob, as for any git object; `sidedb export` writes them out |

    **My recommendation is C, moving everything.** It finishes what the design set out to do: no task data in the working tree, and no commits for reviews. It also avoids B's cost of putting large, never-merged text into CRDT documents. Attachments fit sidedb as a general crate: other applications have files that belong to an item too.

    **If you agree, the design would change in these places:**
    - §2.1 gains attachments.
    - §5.1 drops "a round's diff stays a file".
    - §3.2's tree gains `blobs/<hash>`, and §4.1's SQLite file gains a table for them.
    - §10 question 7 is settled.
    - §9 gains S12 (attachments), and A6 widens to rounds.
    - The review folder in the working tree goes away. Its diffs move with `atm db convert` (A8).
    - **Hakan Serce** · 2026-12-15T18:03:07Z · c15
      I am also thinking we should move everything. Projects can define which store they want to use for each of tasks and reviews separately, so if folks prefer keeping folder/files in the repo they can keep using the current db implementation for reviews, anyway, we should keep this option.

      Separately, I think we need to optimize the diff of diffs part. We don't need to store anything, We should be able to define the diff in terms of the commits it is involved with, so instead of storing the actual diff, we can simply store how to deterministically calculate the diff, then the actual diff becomes a not-committed, not-stored, but cached-for-performance transient data. Can we actually create a task for this in the Reviews that work sprint?
      - **claude:04883633** · 2026-12-15T18:04:51Z · c16
        Agreed on both points. Round 7 updates the design, and the task is created.

        **Move everything, with the store chosen per project.** §5.2 already sets `store` and `reviews` separately. It now says so outright: a project can keep its reviews as folders of files in the repository while its tasks are on sidedb, or the other way round. Today's implementations stay supported and aren't retired by this design. A6 now has to pass on both.

        **Rounds as recipes: ATM-1071, in Code Reviews That Work.** "A review round stores how to compute its diff, never the diff."
        - **The recipe:** the task's own commits, not a plain range, so interleaved tasks' commits stay out (that also fixes ATM-IN-43's case). It also records the diff options under a version. A `--file` or `--uncommitted` round gets a commit atm makes on no branch, the way `git stash` does.
        - **What's never stored:** the round's diff and the diff between rounds. Both are computed when shown and cached in `.git/atm/`, never in the working tree.
        - **Commits kept reachable:** under `refs/atm/rounds/<CR>/<N>`, pushed with the review, so a rebase or `git gc` can't drop them. The task decides what a clone without those refs sees.
        - **Old rounds** keep reading from their `.diff` files.
        - **Order:** it depends on ATM-979, so the rounds' scenario tests check it, and sidedb's A6 now depends on it.

        **This also simplifies sidedb.** With nothing to store, a round is a small item, so the attachments I proposed in the comparison (option C, S12) aren't needed. §5.1, §8, A6, the order graph and §10 question 7 (now settled) are updated.

## docs/git-ref-store-design.md:430 · round 7 · t8
> ### 9.3 atm's tasks (A1 to A12)

- [x] **Hakan Serce** · 2026-12-15T18:06:11Z · c17
  as a first task here we should create the repo, and bootstrap with this design document. And create a placeholder crate in crates.io
  - **claude:04883633** · 2026-12-15T18:07:24Z · c20
    Done: this is now **A0**, the first task in §9.3, and ATM-1066 is that task.
    - **Create `solo-swe/sidedb`:** public, Apache-2.0.
    - **Bootstrap it with this design:** the design as its first document, a README that links to it, and S1 to S11 as its own task list.
    - **Hold the name:** publish a placeholder `sidedb` 0.0.0 on crates.io, an empty library whose README says what it will be.

    S1 (the skeleton) now follows A0 on the new repository. ATM-1066's description now lists these steps.

    Creating the repository and publishing to crates.io both act outside this repository, so I'll ask you before each one when the task runs.

## docs/git-ref-store-design.md:487 · round 7 · t9
> 2. **One document per item** (recommended: small sync units, lazy loading, per-item history and trimming) or one per

- [x] **Hakan Serce** · 2026-12-15T18:06:40Z · c18
  one per item
  - **claude:04883633** · 2026-12-15T18:07:24Z · c21
    Settled in §10 question 2: one document per item.

## docs/git-ref-store-design.md:489 · round 7 · t10
> 3. **The index:** SQLite with FTS5 (recommended), tantivy plus tables, or an index of our own?

- [x] **Hakan Serce** · 2026-12-15T18:06:59Z · c19
  sqlite + fts5
  - **claude:04883633** · 2026-12-15T18:07:25Z · c22
    Settled in §10 question 3: SQLite with FTS5.

## docs/git-ref-store-design.md:490 · round 8 · t11
> 4. **Claims:** synced, so machines see each other's claims (recommended), or kept local as today?

- [x] **Hakan Serce** · 2026-12-15T18:07:42Z · c23
  synced, but we should be able to keep going when machines are offline, and sync when back online.
  - **claude:04883633** · 2026-12-15T18:08:09Z · c24
    Settled in §10 question 4, and in §5.2’s claims: synced, and claiming never waits for the network. Offline, a machine claims and works on the state it last synced. Its claims go out when it is back online, and two claims on one task made apart are resolved then (the earlier one kept by its time, the other agent told at its next command). A7’s test covers it: claims made on two machines while offline, then synced.

## docs/git-ref-store-design.md:432 · round 9 · t12
> ### 9.3 atm's tasks (A1 to A12)

- [x] **Hakan Serce** · 2026-12-15T18:12:13Z · c25
  As we are going to move sidedb design to its own repo, it will be easier if we separate this doc into two: 1- sidedb design, 2- a design of how atm will use sidedb (1st will go and seed sidedb repo, 2nd will remain here)
  - **claude:04883633** · 2026-12-15T18:15:55Z · c27
    Done. The design is now two documents, both in this review from round 10.

    **1. `docs/sidedb-design.md` (new), which seeds sidedb's repository.**
    - What it covers:
      - the summary;
      - the data model (§2: items, IDs, kinds, the index, derived data);
      - sync (§3: the git-ref transport, concurrent writes, peers);
      - storage (§4: the SQLite file, trimming, the encoding policy, export);
      - the crate's own security (§5) and the crate in public (§6);
      - its plan (§7: what the spike changed, and S1 to S11 with their order);
      - its decisions (§8: the name, one document per item, SQLite with FTS5) and what its first ADR records.
    - atm appears only as the first user, in examples.
    - §2 to §4 keep their old numbers, so the spike report's references still hold.

    **2. `docs/git-ref-store-design.md`, which stays here as atm on sidedb.**
    - What it covers:
      - the summary and what it changes for users;
      - atm's kinds (rounds are now a kind of their own), keys and hooks;
      - ADR-013's parts, chosen per project and per store;
      - claims, and where the SQLite file lives;
      - what the rules see, with the concurrent writes going through ADR-012 §6;
      - what's carried over from round 1 (the ref, worktrees, migration, atm's security);
      - where atm is wired to today's stores;
      - atm's tasks A0 to A12 with their order (sidedb's tasks shown as one box);
      - the open questions and the ADR.
    - I kept its path, so links in tasks and earlier reviews still work.
    - Its open questions keep their numbers (4 to 8), so earlier replies still point at the right one.

    I also updated the links in ATM-1066's description and in the spike report.

## docs/git-ref-store-design.md:498 · round 9 · t13
> 5. **Status and branches:** "done everywhere at once", with merged PRs saying when work reached the base branch? Or

- [x] **Hakan Serce** · 2026-12-15T18:15:08Z · c26
  we should sync sidedb as frequently as possible, asynchronously, with a configurable sync frequency. 

  is 5 about that or something else?
  - **claude:04883633** · 2026-12-15T18:15:55Z · c28
    **5 is something else.** It's about *where* a task's status is seen, not how often it syncs.
    - **Today:** a task's status lives in `tasks.json`, a file on each branch. A task marked done on a feature branch still shows to do on `main` until that branch merges.
    - **On sidedb:** the status is in one place for every branch and worktree.
    - **The question:** should a task show done everywhere at once, with the merged PR saying when its work reached the base branch? Or should atm show "done on `<branch>`" until it merges? I've reworded question 5 to say this, and that it isn't about sync frequency.

    **Sync frequency is now in both designs** (round 10):
    - **atm (§2.2):** no command waits for the network. A write commits to the local ref and returns. `atm service`, the one server per user, syncs every project on sidedb in the background: soon after a local write, and otherwise every `store.sync_interval`. That's configurable per project, a minute by default.
      - Offline, it retries quietly, and the dashboard's sync line says how long it has been.
      - `atm sync` syncs at once.
      - A4 now covers this. Its "done when" adds: a change on one machine shows on the other within the interval with no command run there, and offline commands keep working.
    - **sidedb (§3.1):** a sync is made to run often. With nothing new, the git transport asks the remote for its ref's commit and stops there. It pushes only when there are local changes. A failed sync leaves the replica as it was. S10's "done when" adds that a sync with nothing new costs one remote query and writes nothing.
    - **Hakan Serce** · 2026-12-15T18:19:28Z · c29
      Let's think about this done-on-branch vs done-everywhere comparison from a different perspective, what if we were using JIRA for instance for task management. What would we do?
      - **claude:04883633** · 2026-12-15T18:19:49Z · c30
        Good lens. With Jira, nobody asks this question, because of three things:

        1. **The status is global.** An issue has one status, in one place. It never varies by branch: Jira doesn't know branches exist until a tool tells it.
        2. **The code's whereabouts are shown beside the status, not as the status.** Jira's development panel on an issue lists the branches, commits and pull requests that mention its key, and whether each PR is open, merged or declined. Its fix version says which release contains the work. "Done, and its PR merged into main, in 0.51.0" is read off the two together.
        3. **Automation ties them, when a team wants that.** A workflow rule moves an issue to In Review when its PR opens and to Done when the PR merges into the main branch. Or the workflow forbids Done while a linked PR is still open. It's the team's choice, in its workflow, not a property of the data.

        **For atm, that answers question 5 as "done everywhere at once", plus where the work is:**
        - **One status per task, on sidedb, seen from every branch and worktree:** what question 5 calls done everywhere.
        - **Where its work is, shown beside the status, derived and never stored:**
          - its commits (atm already records them on the task);
          - its branch;
          - its PR, and whether that PR is merged into the base branch (`/atm-push` already records PRs);
          - the release that contains it.

          This is a derived field computed by atm's hook from version control, shown on the card and in details, much like Jira's development panel.
        - **Whether done must wait for the merge is a workflow rule, not the data model.** The `pull-request` workflow could refuse done until the task's PR is merged, or move the task on when it merges. That belongs to the workflow work ATM-974 case 4 has in mind (workflows a project defines). This design doesn't decide it, and makes it easy: the merge is a derived fact a rule can read.

        **What this means for "done on `<branch>`":** it is the derived field, not a second status. A card can say "Done · on `fast-releases`, not in `main` yet" without the status being different per branch.

        If you agree, I'll settle question 5 this way in atm's design, add the derived field to §2.1's kinds and A3's tasks (with the dashboard's part in A9), and note the workflow rule as ATM-974's.
        - **Hakan Serce** · 2026-12-15T18:23:05Z · c33
          agreed
          - **claude:04883633** · 2026-12-15T18:23:40Z · c34
            Done, in round 12.

            - **§6 question 5 is settled:** one status per task, done everywhere at once.
            - **§2.1 gains *Where the work is*.** It is derived from version control and never stored. It shows:
              - the task's commits;
              - the branch they're on;
              - its PR, and whether that PR is merged into the base branch;
              - the release that contains it.

              A card would read "Done · on `fast-releases`, not in `main` yet". This replaces round 1's *done on `<branch>`*.
            - **A3** derives it, with a test before and after a PR merges. **A9** shows it on the card and in the details.
            - **Waiting for the merge before done** is left to the workflows a project defines (ATM-974 case 4).

## docs/git-ref-store-design.md:244 · round 10 · t14
> 6. **The signal ref** (ADR-012 §5.2): retired for projects on sidedb, since the data ref pushed on every start

- [x] **Hakan Serce** · 2026-12-15T18:21:34Z · c31
  this design shows us that the signal ref is a detail of db abstraction, we should fix it as such (create a task) we don't even need an api from the db layer for this I believe. JsonGit dbs use it as part of their impelementation detail, sidedb doesn't. Is that a correct way to look at it? Anything I am missing?
  - **claude:04883633** · 2026-12-15T18:22:45Z · c32
    **Yes, that's the right way to look at it.** The signal exists only because `json-git`'s record is slow: `tasks.json` travels on branches, through PRs, so who's on what needs a fast side channel. sidedb's record syncs every minute on its data ref, claims included, so it needs no signal. ADR-012 §5.3 already half-says this ("`jsongit` implements [Sync] with fetch, the merge driver and the signal ref").

    **What you might be missing (three things):**

    1. **ADR-013 says the opposite.** Its §4 lists "a signal ref in git" as one of the `CoordinationService`'s shared-tier backends (the backends table, and case C5), and names it the default. That's the part to fix. The signal was never a real coordination backend anyway: it has no compare-and-set, so it's "eventual, none exact" in that table, and it belongs to one store.
    2. **"No API" holds, but the rules still need one fact.** `atm loop next` must leave a task someone else is working on. With `json-git` that fact comes from the fetched signals; with sidedb it comes from synced `claim` items. So the interface isn't a signal API. It's that fact, in the model the rules read: the store's view of a task, or the coordination service's answer, says "being worked on by X elsewhere", and nothing above the store knows how it was learned.
    3. **It's only a design so far.** No code writes or reads `refs/atm/people/*` today. So the fix costs nothing but the ADRs, and the signal is built (if ever) inside the `json-git` store.

    **Done:**
    - **ATM-1072 (new, in the backlog):** "The signal ref is the JSON store's implementation detail, not a coordination backend". It changes ADR-013 §4 and ADR-012 §5.2–5.3, through a new ADR or inside ADR-017 if A1 comes first.
    - **Question 6** in atm's design is settled this way.
    - **Hakan Serce** · 2026-12-15T18:29:32Z · c35
      I am starting to question the whole claim and coordinationservice abstraction. Again let's look at it from the lens of JIRA, because it is a valid usecase. How does this work with folks using JIRA? It is just who the task is assigned to correct? Maybe in this case we need a human task owner and an agent task worker? How would that work in JIRA? There is no claims there. 

      Also, a big part of needing claims and coordination service is not being able to sync the task db, correct? So we needed a lighter weight thing that we can sync in peculiar ways. In sidedb we can sync the whole thing as an example. JIRA or GH Issues will be the same? Is that right?
      - **claude:04883633** · 2026-12-15T18:30:11Z · c36
        You're right on both points, with one thing JIRA doesn't cover. I haven't changed the design: this is my analysis, to agree on first.

        **How JIRA does it: no claims, just the record.**
        - Coordination is the assignee plus the status: "In Progress, assigned to Ada". Everyone reads the same record at once, so you see who has a task before you take it.
        - There's no lock. Two people assigning themselves at the same moment is last-write-wins, and that's rare and visible.
        - There's no lease either. An abandoned In Progress stays until a person notices.

        **Human owner and agent worker: yes, and that's how the tools already do it.**
        - GitHub's coding agent is assigned to an issue like a person: you assign the issue to the agent, it works and opens a PR, and the human who asked stays responsible.
        - JIRA does the same with an agent as a user. The assignee is the worker, and the accountable person is the reporter or an "owner" field.
        - For atm, that's two fields on a task:
          - **owner:** the person, ADR-012's assignment;
          - **worker:** who is on it now, an agent or the person.

        **Claims mostly exist because the task store doesn't sync: yes.** Today's claim does four jobs:

        | Job | Why it's a claim today | With a store that syncs (sidedb, JIRA, GitHub Issues) |
        |---|---|---|
        | 1. Two agents never take one task | `tasks.json` differs per branch and per worktree, so the record can't say who's on what | the record's **worker** field does it, as JIRA's assignee does |
        | 2. A crashed agent's task comes back (the lease) | the record can't be written every few minutes | a **heartbeat** on the worker (last seen). On sidedb it's a field that syncs. On JIRA or GitHub, write it rarely (every 15 minutes, say) or keep it local |
        | 3. One code-changing agent per working copy (ADR-013 C2) | it's about this machine's folders, not the task | **still local**: a lock in the clone, whatever the store |
        | 4. A session's current task (C3) | the same | **still local**: the session's own state |

        So jobs 1 and 2 move into the record, as **owner, worker and the worker's heartbeat**, which every task store can carry. Jobs 3 and 4 are about the machine, not the project, and stay a small local lock. The `CoordinationService` as a cross-machine abstraction, with its backends, tiers and domains (ADR-013 §4), has nothing left to do.

        **JIRA and GitHub Issues: the same, with one difference.**
        - They're central and near-instant, so taking a task is close to exact. But they need the network, and with no compare-and-set two agents can still both take one task at the same moment, which then shows.
        - sidedb is the reverse. It works offline, and a minute's window resolves at the merge (the earlier start kept). The worker field and the conflict rule are the same either way.
        - `json-git` stays the odd one out: its record is slow. The signal ref (ATM-1072) was its way to publish the worker field faster.

        **What this would change if you agree** (a bigger change than one design comment, so a task):
        - **ADR-013 §4** is replaced: coordination is the record's owner, worker and heartbeat, plus a local lock for working copies and sessions. ATM-1072's signal ref becomes how `json-git` publishes the worker field.
        - **In this design:** A2c becomes "the local lock, out of the claims store". A7 becomes "worker and heartbeat as task fields", and the `claim` kind goes.
        - **It overlaps ATM-974** (reviews and approvals across sessions, machines and people), which asks the same "who owns this, who's on it" question about reviews.

        I suggest a design task in Code Reviews That Work beside ATM-974, or folded into ATM-974, so owner, worker and review ownership are designed together. Which do you prefer?
        - **Hakan Serce** · 2026-12-15T18:38:00Z · c37
          Mostly agreed, one thing I would like to ease a bit is the "lock" aspect. This aspect of claims has been hurting us a lot, as we had to go through multiple repeated steps on the workflow to be able to get a task back to a working state when there is a handover or a claude restart. This is also captured in one of the tasks inthe Reviews that work sprint. Other than that, I am aligned.
          - **claude:04883633** · 2026-12-15T18:39:43Z · c38
            Agreed, and done in round 13: **no lock**. The worker field informs and never refuses.

            **atm's design, §2.2, now says:**
            - **Owner, worker, heartbeat** are the task's own fields, synced like the rest.
            - **`atm loop next` skips** a task with a live worker. That's all two agents need to stay apart.
            - **Taking a task on purpose takes it over in one step.** This covers a handover, a restarted session, or someone running `atm task state … in_progress`. The worker changes, the handover goes in the task's history, and the old worker is told at its next command. Nothing has to go back to to do first.
            - **A person is never blocked** by an agent's worker field.
            - **An idle worker** (no heartbeat for a while) is shown, and anyone may pick the task up.
            - **What's about one machine stays local, as warnings naming the other session:** one code-changing agent per working copy, and a session's current task.
            - The `claim` kind and ADR-013 §4's coordination service are gone. Question 4 is settled this way, A2c and A7 are rewritten, and the ADR list says it.

            **The task:** I folded it into **ATM-974** as case 5. ATM-974 is the task you meant: its cases 1 and 3 are the handover and restart detours. Owner and worker for tasks are now designed there together with review ownership, so one model covers both. A7 depends on it. ATM-1020's audit of the refusals feeds it, as before.
