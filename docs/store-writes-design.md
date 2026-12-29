# How atm writes, without a transaction (ATM-1384, a design to review)

Decided with Hakan (2026-12-28): the Store promises no transaction. sidedb 0.8 has none across items
(`Database::batch`: "It isn't a transaction: each write is saved by itself, other processes see it at once, and an
error undoes none"), and a Jira store has none either. This document says how atm writes instead.

## What happens today

A rule changes a working copy of what it read (`ChangeData`). The scope it read (`changes/scope.rs`) turns that into
a `ChangeSet`: each task before and after, the tasks created and removed, the settings before and after. Then
`Store::write_changes` writes it under the store's isolation:

- **The files store** applies it to its record under its lock and writes each file once. That is all or nothing.
- **sidedb** takes the files store's lock, reads every record the set names and refuses with `Conflict` if one moved.
  Then it writes them one by one in `Database::batch`, and an error halfway keeps what was written.
- **The memory store** applies it under its mutex.

`Project::write_changes` holds the local record (the claims) inside that call. `retried` reruns the rule on
`Conflict`, up to 50 times.

The DAOs' own `create`, `update` and `delete` exist, but only tests call them.

## The design

### 1. Read, decide, write

A rule has two parts, and only one of them is worth keeping.

- **The decision** is what a status change, a delete, a claim or a sprint edit decides: the refusals ("X is in
  progress", "waited for by Y"), which records change and how, the duplicate closed with a task, the next number.
  It is a pure function of the records, and most of atm-lib's unit tests test it. It stays.
- **The machinery around it** is `ChangeData`, `TaskScope` and `ChangeSet`, left from the store that was one file.
  `TaskScope` guesses before the rule runs which tasks it may read (the named ones, the claimed ones, what they
  reference, the archived ones, the dependencies closed, the highest number, the tasks holding a value), and on the
  files store reads the whole project. It packs them into a `ProjectRecord`, so the rule acts as if it held the whole
  file. `ChangeSet` diffs before and after to find out what the rule did. It all goes.

Each command becomes three steps:

1. **Read**: the command reads what its decision needs through the DAOs, each read the query it means ("the tasks
   that wait for X": `list` with a condition, not a scan of a copy). The command knows what that is, so nothing is
   guessed.
2. **Decide**: a pure function takes those records, with the claims from the local record, the actor and the time,
   and returns its outcome and the writes it decided:

   ```rust
   pub(crate) struct Decision<T> {
       outcome: T,
       writes: Vec<RecordWrite>,
       claims: Vec<ClaimChange>,
   }

   pub enum RecordWrite {
       CreateTask(Box<Task>),
       UpdateTask(TaskId, FieldChanges<Task>),
       RemoveTask(TaskId),
       UpdateProject(ProjectUid, FieldChanges<Project>),
       CreateSprint(Sprint),
       UpdateSprint(SprintId, FieldChanges<Sprint>),
       DeleteSprint(SprintId),
       CreateRelease(Release),
       UpdateRelease(ReleaseId, FieldChanges<Release>),
   }
   ```

   Its inputs are a type of its own (a status change takes the task, its duplicate, the tasks it waits for and the
   claims), not `&mut ChangeData`. Its tests build those records and check the outcome and the writes.

   As built (ATM-1400): a new sprint's place is its own `manual_order`, so `CreateSprint` carries the sprint alone.
   Releases have one too (ATM-1388). A sprint or a release is named by its ID, so a rename is a delete and a create:
   the rename gives it the order that puts it back where it was. A rename that changes only the case is a
   `RenameSprint`, which deletes the old ID before it makes the new one, as two sprint names may not differ by case
   alone.
   `FieldChanges::between(read, after)` keeps both records and names the fields that differ, each a variant of the
   record's own field enum (`TaskField`, `SprintField`, …: atm-common's `RecordFields`, made beside each record by a
   macro that fails to compile when a field is left out). An update compares and copies those fields one by one; the
   record it writes is the one just read with them taken from `after`, so it carries that read's version. The claim changes are `ClaimChange::Set` and `ClaimChange::Remove`; `Project::write_records(writes,
   claims)` writes both.
3. **Write**: one writer, atm-lib's, applies the writes through the DAOs in one batch (§2), in the order of §4, then
   the claim changes to the local record.

`ChangeData`, `TaskScope`, `ChangeSet` and `Store::write_changes` go. The commands move over one at a time, as the
DAOs did: about 25 files and their tests, each its own commit.

**The alternative** was rules calling the DAOs themselves: none of the machinery either, but the decisions mixed with
reading and writing, their tests needing a store, and each rule ordering its own writes for a retry.

### 2. The batch: a bracket, not a handle

A batch is the writes of one command, sent together, in the plan's order: not records grouped by a field, and not a
transaction.

```rust
impl TaskStore {
    /// `work`'s writes, sent as one batch the way this store writes best: the files store writes each file once at
    /// the end, sidedb in one `Database::batch`, the memory store under its lock. No all-or-nothing promise: a write
    /// that fails leaves the ones before it written.
    pub fn batch<T>(&self, work: impl FnOnce(&Self) -> Result<T>) -> Result<T>;
}
```

As built (ATM-1400): the memory store writes each as it comes, since its DAOs take its lock for each write and
holding it across the batch would leave them waiting on it. While a files store batch is open, a read sees the writes
held so far. A write that fails ends the batch with the writes before it written.

Inside `work`, the DAOs are taken as anywhere else (`store.task_dao()?.update(..)?`). The files store's `TaskFiles`
holds its writes while a batch is open and writes the files when it closes. On `TaskStore` (the enum of known stores)
rather than on `Store`, because the DAOs are generic (`impl Dao`) and need the concrete store.

**The alternative** is a batch object handing out its own DAOs (`store.batch(|b| b.task_dao().update(..))`). It
makes "inside a batch" visible in the types, but every store would need a second set of DAOs, or DAOs that know
whether a batch is open.

### 3. The author: given when the store is opened

The author is whoever runs this atm: the project's actor, a person (from their git identity) or an agent. The store
records it on each change it writes (sidedb on the revision, `Database::with_author`), which is how a task's history
shows who changed what. It is not a field of a record: the assignee, the worker and the claim's holder stay data a
decision writes like any other. Hakan reassigning a task to an agent writes `assignee` on the task, and the
revision's author is Hakan.

`write_as` goes. The store factory gets the actor with the configuration
(`StoreRegistry::open_store(key, config, author)`), as sidedb's handle takes its author when it is made. A project
that changes actor opens its store again. That's cheap: nothing is read until asked for.

As built (ATM-1400): `Store::write_as` is gone. A project opened before its actor is known gets its store handle made
again for the actor (`TaskStore::written_by`: sidedb makes its database handle again with the author, and the other
stores record none).

### 4. Idempotent writes, replayed

Every write can be applied twice with the effect of once, so a batch that stopped halfway (a crash, a timeout, a
conflict) is finished by writing it again from the start. A retry replays the writes, not the decision.

- **An update sets fields to values** (`FieldChanges`: `status = done`, `assignee = X`), never "add one" or "toggle".
  It is conditional on the version it read (ATM-1376). On `Conflict` the writer reads the record again:
  - the fields it sets already hold its values: done (an earlier attempt of ours went through);
  - other fields moved: it sets its fields on the new version, as sidedb's `Items::update(id, read_at, change)`
    merges, refusing only when one field gets two values;
  - another writer set one of the same fields: the command reads again and decides again, on the new state.
- **A create carries its id**, chosen by atm in the decision, never by the store. A create of an id that exists with
  the same content is done, so a replay never makes a second task. The task's number is chosen in the decision too,
  and the project's next number is written as a value (`next = n + 1`), not incremented.
- **A delete of what is gone is done.**
- **An entry added to a list** (a note, a code review, a history entry) has an id of its own, given in the decision,
  and one already there is skipped. A note has no id today: giving notes one is the first task (below).

The order, so that a batch stopped halfway leaves the fewest odd states (a retry no longer depends on it):

1. **The project** (its settings, the next number): what the other writes depend on.
2. **Sprints and releases** created or changed, before the tasks that name them.
3. **Tasks**: created, then updated, then removed. Within a status change, the task asked for comes first, then what
   follows from it (a duplicate closed with it).
4. **Sprints and releases deleted**, after no task names them.
5. **The claims**, in the local record, after the store.

The cases to check:

- **A status change with its duplicate**, stopped between them: the replay finds the task done (a no-op) and writes
  the duplicate.
- **Archiving**: on the files store, a move between collections, in one file write per file, as today. sidedb keeps
  no archive.
- **Settings with tasks** (a status's ID changed, which rewrites the tasks holding it): only the files store allows
  it, and its batch writes one file, so nothing is seen halfway. sidedb keeps a status's ID fixed
  (`StatusIdSupport::Fixed`), so a rename there is its label, the project alone.

### 5. No lock above the stores

The Store promises nothing about locking. A store that needs a lock keeps it inside its implementation: the files
store keeps its own (`jsongit::lock`), as its file write reads and writes whole files. The sidedb store stops
borrowing it: sidedb serializes writes between processes itself, and each write checked against its record's version
shows an interleaving as `Conflict`.

## The tasks

1. **Notes get ids**: each note (and any other list entry without one) gets an id when it is made; the readers keep
   reading notes without one.
2. **The writer**: `RecordWrite`, `FieldChanges`, `TaskStore::batch` and the idempotent apply of §4, with their
   tests on each store; the author given at open (§3); the sidedb store without the lock (§5).
3. **The commands, one at a time**: each command's read, its decision with its own input type, and its writes,
   until nothing calls `write_changes`; then `ChangeData`, `TaskScope`, `ChangeSet` and `Store::write_changes` go.
4. **The archive through the task DAO** (ATM-1388), after 3.

Done: every command reads, decides and writes through the writer; `TaskScope`, `Store::write_changes`,
`Store::archive_record` and `Project::write_changes` are gone. `ChangeData` and `ChangeSet` stay inside atm-db, crate
private, as the form a store's DAOs apply their writes in.
