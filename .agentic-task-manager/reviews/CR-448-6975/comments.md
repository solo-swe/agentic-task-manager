## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T03:33:36Z · c1
  Folders are implementation details of review store, hide it behind its abstraction
  - **claude:04883633** · 2026-12-19T03:34:08Z · c2
    Agreed that folders belong to the store. Here's where they are in this round, and the two things your comment could mean. Tell me which you want and I'll do it.

    **Where folders show today.** Only inside the folder store (`crates/atm-review/src/folder.rs`, `FileStore`): `folder_names`, `read_folders`, `review_key`, `find`. Nothing above the store sees one. The `ReviewStore` trait gains only a doc line, "a keyed lookup, whose cost doesn't grow with the number of reviews", and callers still ask `get_review(reference)`. The review's title and summary do say "by its folder", which reads as if folders were the interface. That's my wording, not the code.

    **What you may mean:**
    1. **The words.** The title, summary and task should say what the store promises (a review found by its reference without reading the others), not how this store keeps it. A wording change only: I'd retitle the review and the task.
    2. **An index inside the store.** `find` itself knows the folder name format (`CR-<n>-<hex>`) and parses references against it. I'd put that behind a store-private index: "the places that may hold this reference", which `FileStore` answers from its folder names. `find` then asks the index and reads those places, knowing nothing of names. A sidedb store (ADR-017) or the memory store answers the same question its own way, and the lookup rule (a reference counts only the reviews of its number, a fallback to every place) is written and tested once, above them.

    I'd do 2, which brings 1 with it. It's a round on this review: the same tests, plus the index's own table.
