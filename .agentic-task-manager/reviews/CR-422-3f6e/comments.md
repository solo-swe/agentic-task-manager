## docs/item-store-spike.md:1 · round 1 · t1
> # Spike: Loro carries the item store (ATM-1065)

- [ ] **Hakan Serce** · 2026-12-15T16:48:00Z · c1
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
