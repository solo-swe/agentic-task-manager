# ADR-021: Rules emit change sets

Status: proposed (2026-12-25), for Hakan's review before any of the lean-commands tasks h1 to h4. Follows
[the lean-commands design](../lean-commands-design.md) §3.3. Round 2: option A, as Hakan chose in CR-539 (round 1
proposed B).

## Context

Every change atm makes goes through `Store::change(closure)`: the store hands the closure a `ChangeData` holding the
project's **whole record** (settings and every working task), the rule changes it in place, and the store works out
what changed by comparing the record before and after. About 45 rules in 30 files of atm-lib do this, from a status
change to a sprint rename.

That was cheap when the record was one JSON file read once. On a store that reads by key it is the cost of a change:
on 10,000 tasks a status change reads and decodes every item (about 530 ms), runs the rules over all of them, compares
every item (about 20 ms) to write one (3 ms), and reads every item back. The guard in the CLI suite counts it: a
command about one task reads every item once on sidedb, two or three times on the files.

What a rule needs is almost always small: the task it changes, the tasks that decide whether it may (its dependencies,
the agent's other claims), the tasks its change affects (those it makes ready), and the settings. A few rules do need
every task's field: a vocabulary or component rename touches every task holding the old name, the archive moves every
finished task, `db convert` and `db migrate` carry everything.

## Options

**A. Rules emit explicit change sets.** Each rule reads what it needs and returns operations: create this item, set
these fields, unset those, add or remove this link. The store applies the operations. Every rule is rewritten to
produce operations instead of editing a record, and every rule's tests with it.

**B. Scoped changes, the change set worked out by the store.** A rule declares a scope; the store hands it a record of
that scope alone; the rule edits it as today and the store compares the scope before and after. Rules keep their
code, at the risk of a rule reading beyond its scope and silently seeing too little.

**C. Keep the whole record and make reading it cheaper.** Cache it in `atm service`. A change still compares every
item, and without the service every command still reads everything.

## Decision

**A.** A rule says what changes; nothing compares records to find it out.

1. **The change set** is a type of atm-db's interface, in atm's words, no store's: an ordered list of operations on
   items of a collection (tasks, the settings, the inbox): **create** an item with its fields; **set** fields and
   **unset** fields on an item, each with the value it had, so the change set reverses; **add** and **remove** a link
   (a dependency, a review on a task); **remove** an item; **move** an item between the working tasks and the archive.
2. **A rule reads what it needs, by name.** Through the store's reads (`read_tasks`, `tasks_naming`,
   `tasks_numbered`, `settings_record`, the page query): the task it changes, its dependencies, the agent's active
   tasks, the settings. No rule is handed every task. What used to count the record asks the store: the next free
   number from the settings' `next_number`, a dependency cycle by walking `read_tasks` from the new dependency, a
   key's holder by `tasks_numbered`.
3. **A rule returns its change set and its outcome** (what it says it did, the tasks it made ready): it decides, it
   doesn't write. The rule is a function of what it read; its tests give it items and check the operations it returns,
   with no store.
4. **The store applies the change set** and checks it against what it holds: a set whose recorded value isn't the
   item's current one (another writer came between the read and the write) refuses the whole change set, and the
   command reads again and retries once. On sidedb the change set is one batch of import lines, no read back (the
   batch says what it wrote); on the files, the file under its lock, patched and written.
5. **Rules over every holder of a value** (a vocabulary or component rename, the archive) find the holders with a
   query on that field and emit a set (or a move) per holder; `db convert` and `db migrate` emit creates. None reads
   every task to find a handful.
6. **What follows a change** (the tasks it made ready, the view printed) is read from the change set and the rule's
   outcome, never by reading every task again.
7. **Undo** reverses a change set: each set carries the value it replaced, each create its item, each remove what it
   removed. Redo applies it again.
8. **Keys two clones gave alike** are renumbered when a sync brings the other clone's tasks, not on every change.

## Consequences

- A status change, a note, an edit or a comment on 10,000 tasks reads a handful of items and writes one; the guard's
  to-do cases pass as the rules move.
- Every rule is rewritten, with its tests, its undo and its follow-ups. Rules move one at a time: the store takes a
  change set beside the whole-record `change` until the last rule has moved (task i removes the whole-record path).
  The order: the per-task rules (state, claims, block, release: h1), then edits, notes, the conversation, add, undo
  and redo (h2), the lists and settings, renames and the archive among them (h3), the inbox (h4).
- A rule can't silently see too little: it reads only what it names, and what it didn't name it doesn't have. A rule
  that reads too little is wrong in a way its own unit tests show, as they give it exactly what it reads.
- The rules' tests get simpler: items in, operations out, no store and no record to build.
- Concurrent writers are caught by the recorded values (4) rather than by a lock over a whole-record compare.
