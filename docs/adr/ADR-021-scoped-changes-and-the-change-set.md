# ADR-021: Scoped changes and the change set

Status: proposed (2026-12-25), for Hakan's review before any of the lean-commands tasks h1 to h4. Follows
[the lean-commands design](../lean-commands-design.md) §3.3.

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
every task: a vocabulary or component rename touches every task holding the old name, the archive moves every finished
task, `db convert` and `db migrate` carry everything.

## Options

**A. Rules emit explicit change sets.** Each rule reads what it needs and returns operations: create this item, set
these fields, unset those, add or remove this link. The store applies the operations. The most precise, but every
rule is rewritten to produce operations instead of editing a record, and every rule's tests with it: 45 rules, their
undo and their follow-ups.

**B. Scoped changes, the change set worked out by the store.** A rule says what it needs (its **scope**); the store
reads only that and hands the closure a `ChangeData` whose record holds the settings and the scope's tasks; the rule
edits it exactly as today; the store compares **the scope** before and after and writes the difference, its **change
set**. Rules keep their code. What changes is what they are given and what is compared.

**C. Keep the whole record and make reading it cheaper.** Cache it in `atm service`, decode lazily. Helps every
command, but a change still compares every item, and without the service every command still reads everything.

## Decision

**B**, with the change set as a type of its own so that A stays open for the rules that gain from it later.

1. **A scope** is what a change reads: the settings; tasks by ID; for each of them, optionally, its dependencies, the
   tasks naming it (`tasks_naming`), the agent's own active tasks; or **everything**. A rule declares its scope with the
   change: `project.change_in(scope, closure)`. `project.change(closure)` stays, as `Scope::Everything`, for the rules
   that need every task, and is where every rule starts until it is moved.
2. **The store reads the scope** with the reads it already has (`read_tasks`, `tasks_naming`, `settings_record`, the
   page query). A store without them (the files) reads everything, as today: its cost is one parse either way.
3. **`ChangeData` holds the scope's record**, marked as partial, so a helper that would need every task (a cycle check
   over the whole graph, the next free number) asks the store instead of counting what it was handed. Such helpers are
   listed and moved with the first rules (task h1): the next number from the settings' `next_number`, a dependency
   cycle by walking `read_tasks` from the new dependency, a key's holder by `tasks_numbered`.
4. **The change set** is the difference of the scope before and after: items created, fields set and unset per item,
   links added and removed, items removed. The store writes exactly that: on sidedb one batch of import lines and no
   read back (the batch says what it wrote); on the files the file under its lock, patched and written. A task outside
   the scope is never compared, never written.
5. **What follows a change** (the tasks it made ready, the view printed) is read from the change set and a scoped read,
   never by reading every task again.
6. **Keys two clones gave alike** are renumbered when a sync brings the other clone's tasks, not on every change.
7. **Undo** keeps working on change sets: the change set of a change is what its undo reverses.

## Consequences

- A status change, a note, an edit or a comment on 10,000 tasks reads a handful of items and writes one; the guard's
  to-do cases pass as the rules move.
- Rules move one at a time behind `change_in`; nothing changes for a rule until it does. The order (h1 to h4): the
  per-task rules (state, note, edit, conversation, claims) first, then the ones with follow-ups (sprints, releases),
  then those that stay on `Everything` (renames, archive, convert), which are listed as such.
- The risk is a rule that reads beyond its scope and silently sees too little. Against it: the partial mark (3), each
  moved rule's tests run with a store that answers only the scope (a memory store reading lazily), and the CLI suite
  runs every rule on both stores.
- `ChangeData`'s whole-record mode stays for the rules that need it; no rule is rewritten to produce operations unless it
  gains from it.
