# ADR-020: A collection is a task attribute, seen through filtered views of one store

- **Status:** proposed, 2026-12-23 (ATM-1179)
- **Replaces:** [ADR-019](ADR-019-the-inbox-as-a-collection-of-the-task-store.md) §3, *the `Store` is opened per
  collection*. The rest of ADR-019 holds: the two collections, their vocabularies and policies, notes and the
  conversation, `from`, one UI and `atm inbox …`.
- **Context:** Hakan (2026-12-22): "collection is a task attribute, isn't it? Why don't we deal with it as such? Why
  do we have to make it a top level concept? It is just an attribute." Under ADR-019 each collection was a store of
  its own, opened twice per project, so jsongit and sidedb each knew which collection they were opened on, and the
  memory store had a second store for the inbox. Then (2026-12-23): give the `Store` a filtered view, itself a store,
  and make the project's two views of its one store when it is opened.

## Decision

1. **A task's `collection` is one of its fields,** set when it is added and never changed. A task without one is of
   `tasks`, which is how every task stored before this decision reads. Numbers stay per collection: `ATM-12` and
   `ATM-IN-12` are both numbered 12.
2. **A project's store holds all its items, of every collection.** It is opened once, from the project's
   configuration, with no collection. How it keeps each collection is its own business. jsongit keeps the files it
   had (`tasks.json`, `inbox.json` and their archives), each item in the file of its collection, with the same
   content as before: an item in `inbox.json` has no `collection` of its own, because the file's settings say it. sidedb
   keeps one indexed `collection` field on each task item, and keeps each collection's settings apart.
3. **A `StoreView` shows one collection of a store, as a store of its own.** It is made by `filtered_view(collection)`
   on the store's shared handle (`SharedStore`). The project gets two views of its one store when it is opened: the
   tasks' view is the store it works on, and the inbox's view is the other. The rules work on a view as they worked
   on a collection's store: its record holds the collection's items, and its settings say the collection.
4. **A write through a view sees only its items.** A new item takes the view's collection, and its number counts that
   collection's items. The other collection's items are put back as they were. Moving an item to another collection
   is refused. The inbox has no settings of its own (they are the tasks'), so a write through its view that changes
   them is refused. The counters each store keeps for itself (the next number, the archive's count, and the next ID of
   a file from before task keys) are not settings.
5. **Each view keeps a filtered copy of the store's data,** built on first use and again after its own writes. After
   a write through one view, the project tells the other to read the store again.
6. **What a view reports.** Its vocabulary is its collection's (the inbox's from its policy). Its stamp and its
   subscriptions are the store's. Its archive, ready tasks, problems and other working copies are the store's,
   filtered to its collection, and its sprint counts are given only for a collection with sprints. Only `atm doctor`'s
   raw read sees the store unfiltered.

## Consequences

- jsongit and sidedb no longer know about collections from the outside: no `on_collection`, and no collection to open
  them on. `StoreRegistry` (ATM-1181) opens a store from its key and parameters alone.
- One store, one lock: a change that touches both collections (inject) is one write of one store.
- A view's filtered copy costs a clone of its collection's items after each write. The large-file benchmark is where to
  watch it.
- The task routes find an item by its key in either collection: editing an inbox item goes through the same route as
  editing a task.
- `atm doctor` reads the store's own problems (an `inbox.json` it can't read, or one still in the inbox's own shape)
  only when the task data it read itself has none: otherwise the store's failure is the same problem said again.
