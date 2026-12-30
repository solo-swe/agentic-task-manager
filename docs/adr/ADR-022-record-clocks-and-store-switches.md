# ADR-022: Records carry their own clocks, one rule merges them, and clones follow a store switch

Status: proposed (2026-12-30), for Hakan's review before ATM-1436 to ATM-1440. Design:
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
