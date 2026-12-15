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

- [ ] **Hakan Serce** · 2026-12-15T17:00:45Z · c3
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

- [ ] **Hakan Serce** · 2026-12-15T17:04:30Z · c5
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

- [ ] **Hakan Serce** · 2026-12-15T17:05:06Z · c6
  is this coming next? new task or using another round for the same task/cr?
  - **claude:04883633** · 2026-12-15T17:06:22Z · c8
    It doesn't need a new round of this review or a new task here.

    - **Where it's planned:** the git transport is step 4 of the design's plan (§9). ATM-1066 creates the item store's own repository, and it already plans the crate's core (step 3) and both transports, the folder one and the git one, as that repository's own work.
    - **When it's measured:** the transport's costs (writing blobs, trees and commits, and git's tree diff) get measured when it's built there.

    The report called this step 3 and called the crate's first tests step 2. Both numbers were off by one. I've fixed them, and the line now names ATM-1066 (round 4).
