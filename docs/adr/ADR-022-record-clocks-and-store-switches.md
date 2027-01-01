# ADR-022: Records carry their own clocks, one rule merges them, and clones follow a store switch

Status: accepted (2026-12-30, Hakan, CR-637). Design:
[store-switch-design.md](../store-switch-design.md). From ATM-IN-85 and ATM-IN-86 (CompMD's data loss); the scenarios
it must pass are `crates/atm-cli/tests/cli/store_switch.rs` (ATM-1434), written first.

## Context

CompMD lost data when a second clone converted to sidedb from its older task files: a task disappeared, a finished
one went back to in progress, two reviews went back to open, for every clone, with no warning. The scenario tests
reproduce it, and find more: a clone converting offline makes its own copies of the same tasks, which the sync then
refuses; a change made on sidedb is lost when another clone converts back to the files; a clone with a change in its
task file can't pull a switch at all.

The cause is one idea missing, not one bug: **a conversion is a change of representation, but every store records
what it carries as new edits, stamped now.** So whichever clone converts later wins, whatever its data's age; a task
missing from its file is deleted; and each store's own merge (git's lines, Loro's Lamport order) decides between
clones by an order that knows nothing of when a field was really changed. Fetching the remote first doesn't fix it (a
clone may be offline), and neither does a setting in one store: the next store would have the same hole.

## Options

**A. Fetch the remote before converting, and refuse when it has a store.** Fails offline, and does nothing for
conversions back, or for a clone that converted before the other's store reached the remote.

**B. A clock in sidedb.** Loro can't backdate a change; sidedb would need a new kind of field. It fixes sidedb alone,
not the files, not a future store, and not deletion by absence.

**C. Records carry their own clocks, and one rule of atm's merges two versions of a record, in every store.**

## Decision

**C.**

1. **Every field change carries a clock**: a hybrid logical clock (wall time in milliseconds, a counter, the clone's
   own ID), which never runs backwards on a clone and moves past every clock the clone has seen. The clocks are part
   of the record, as data every store keeps; a field's value and its clock always travel together.
2. **Stamping happens where a change set is applied** (ADR-021): a create stamps every field it sets, a set or unset
   stamps its field. No rule stamps anything itself.
3. **Deletion is a field with its clock.** A record missing from a file, a store or a conversion's source is never a
   deletion: it is unknown there.
4. **One merge rule, `resolve(version, version) → version`**, in atm's data model: each field keeps the value with the
   higher clock. It is commutative, associative and idempotent, so any number of meetings, in any order, agree.
5. **Every meeting of two versions goes through it**: a conversion into a store that holds data, the files' merge
   driver, a sync in any store (which reports each item it changed as it was before and is after, so atm can settle
   it), and any future store. That is the store contract, in atm's store layer, in no store's words.
6. **A conversion writes records as recorded**: their clocks unchanged, none minted. Converting is then harmless
   anywhere, any number of times, online or offline.
7. **Records from before clocks** take their `updated_at` as every field's clock, with the value itself as a
   deterministic tie-breaker, so two clones converting the same old file write the same.
8. **The committed config names the project's store; each clone records where its own data is.** When the two differ,
   after a pull or seen upstream before one, the clone follows by itself (migrate if needed, convert with `resolve`,
   its record changed last), under the project's lock. `atm db convert` becomes the decision, made in one clone.
9. **A store says what it needs before use**: nothing, an atm build that has it, or a step only the user can take. A
   clone that can't follow stays on its store, loses nothing (by 4 to 6), and says what is needed, to people and
   agents alike. atm never installs anything by itself.

## Consequences

- The scenario tests pass: CompMD's sequence, offline conversions, conversions back and forth, switches before and
  after a pull, a store this atm lacks.
- Concurrent edits of one field keep the later clock's value, everywhere: sidedb's character-by-character merge of a
  text edited in two clones at once gives way to one whole version. Accepted for one rule everywhere.
- Clones whose clocks disagree by a lot can order two unsynced edits wrongly, as any last-writer-wins does; the hybrid
  clock removes it once they have synced, and atm warns of a clock seen far ahead.
- Records grow by a clock per field written since; records written before keep none until changed.
- sidedb needs no new construct: its fields keep the clocks as data, and its sync reports what it changed.
- Two offline clones can still give the same key to different tasks: the existing clash rule, unchanged.

## Amendment: lists only ever added to are merged as a union (2026-12-31, Hakan, ATM-1438)

Decision 4 kept the whole list of the later clock, so two clones adding a note at once would keep one of the two
notes. **The list fields that are only ever added to merge as a union, in every store**, whatever their clocks: a
task's notes (ordered by when they were written), commits and related tasks (each once, in one order), and its
blocks, review rounds, attempts and sprint history (one interval per start, an ended one over one still open, ordered
by start). The field's clock is the later of the two. Each record says which of its fields these are
(`ClockedRecord::ADD_ONLY`); `resolve` stays commutative, associative and idempotent.

The files' merge driver, which also has the two versions' common ancestor, uses `resolve_from_base`: a field only one
side changed comes from that side, so a field written before clocks isn't lost to the other side's later
`updated_at`; a field both changed goes by `resolve`.

## Amendment: on sidedb, each field's clock is a stamp beside it, repaired after a sync (2026-12-31, Hakan, ATM-1457)

sidedb merges a task's fields one by one and can't read one field's clock in another field's rule, so the clocks map
can't decide a sidedb merge. From sidedb's advice (SDB-IN-27), **each task field with a clock has a stamp beside it**:
`<field>_stamp`, holding the field's value and its clock (zero-padded, so its text sorts as the clocks do), written in
the same change. A resolve rule keeps the later stamp. **After each sync, every task pulled or clashing is repaired**:
a clash on a stamp is settled by the later clock, and a field that differs from its stamp's value, or clashes, is
written from it. A repair cut short is done by the next sync. A field an atm from before stamps wrote since its stamp
(its clock in the clocks map is later) is left as it is, and stamped when an atm with stamps next changes it.

Two fields keep sidedb's own merge rather than one whole version: **text** (a task's description) merges character by
character, its stamp holding its clock alone; **the lists only ever added to** (notes, blocks, review rounds,
attempts, sprint history) are pushed, entry by entry, to a sidedb list field beside each (`<field>_added`), which keeps
every replica's entries, and read as the union of the two by the amendment above's rules.

**Related tasks and commits keep the later change's whole list on sidedb**, not the union: a person can take a related
task out, and reopening a task clears its commits, while sidedb's list fields can only be appended to. They become
unions once sidedb can take an entry out of a list field (asked in SDB-IN-28).

## Amendment: a deleted task is kept, in every store (2027-01-01, Hakan, ATM-1458)

Decision 3 in practice. **Deleting a task keeps its record**, with its deletion's clock, later than every clock it
holds; every read, list, count and search leaves a deleted task out, in every store (sidedb, the files, memory). A
deletion decides only while it is later than every change of the task's fields: a change made later on another
clone brings the task back, and `resolve` drops a deletion that no longer decides, as field clocks only grow, so no
later meeting can need it. On sidedb the repair after a sync takes such a deletion away, and settles two clones'
deletions by the later clock. A task made again with a deleted task's ID is resolved with the deleted record, a
task made always stamping when it was written, so a task brought back from the archive is back everywhere.

A conversion carries deleted tasks as any other (decision 6), resolved with the target's; where the source holds a
task in its archive and its deletion in the working file, the archived copy is carried.

In the files, the deleted record stays in the working file, a task moved to the archive leaving one there, and the
merge driver keeps a task with clocks that one side lacks: a missing task is a deletion only where its record can't
carry one, a task holding no clocks that the other side left as the base has it (an older atm's deletion or archive
move). A task with clocks named in `meta.deleted` is deleted by the merge when that entry's time is later than its
last change. The archive file is a store of copies: a task leaving it (brought back, or deleted there) is taken
out, as before.
