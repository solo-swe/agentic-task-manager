# How atm writes, without a transaction (ATM-1384, a design to review)

Decided with Hakan (2026-12-28): the Store promises no transaction. sidedb 0.8 has none across items
(`Database::batch`: "It isn't a transaction: each write is saved by itself, other processes see it at once, and an
error undoes none"), and a Jira store has none either. This document proposes how atm writes instead, for Hakan to
decide before the code changes.

## What happens today

A rule changes a working copy of what it read (`ChangeData`). The scope it read (`changes/scope.rs`) turns that into
a `ChangeSet`: each task before and after, the tasks created and removed, the settings before and after. Then
`Store::write_changes` writes it under the store's isolation:

- **The files store** applies it to its record under its lock and writes each file once. That is all or nothing.
- **sidedb** takes atm's file lock, reads every record the set names and refuses with `Conflict` if one moved. Then
  it writes them one by one in `Database::batch`, and an error halfway keeps what was written.
- **The memory store** applies it under its mutex.

`Project::write_changes` holds the local record (the claims) inside that call. `retried` reruns the rule on
`Conflict`, up to 50 times.

The DAOs' own `create`, `update` and `delete` exist, but only tests call them.

## The proposal

### 1. The rules stay as they are; atm-lib applies their change through the DAOs

A rule still changes a `ChangeData`, and the scope still says what changed, but as a plan of record writes:

```rust
pub(crate) enum RecordWrite {
    CreateTask(Task),
    UpdateTask(Task),          // carries the version it was read at (ATM-1376)
    RemoveTask(TaskId),
    UpdateProject(Project),
    CreateSprint { sprint: Sprint, after: Option<SprintId> },
    UpdateSprint(Sprint),
    DeleteSprint(SprintId),
    CreateRelease(Release),
    UpdateRelease(Release),
}
```

atm-lib writes the plan with the DAOs, one record at a time, in the plan's order. `ChangeSet` (atm-db's,
before/after) goes. The plan is atm-lib's, so the Store only sees DAO calls. The rules and their tests don't change,
which is most of atm-lib. The scope's diffing becomes the plan's maker.

**The alternative** is rules calling the DAOs themselves. That is simpler in principle, but every rule would then
read and write through a store, and lose the pure `ChangeData` it is unit-tested on today. I recommend the plan.

### 2. The batch: a bracket, not a handle

A batch is the writes of one command, sent together, in the plan's order: not records grouped by a field, and not a
transaction.

```rust
impl TaskStore {
    /// `work`'s writes, sent as one batch the way this store writes best: the files store writes each file once at
    /// the end, sidedb in one `Database::batch`, the memory store under its lock. No all-or-nothing promise: a write
    /// that fails leaves the ones before it written.
    pub fn batch<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T>;
}
```

Inside `work`, the DAOs are taken as anywhere else (`store.task_dao()?.update(&task)?`). The files store's
`TaskFiles` holds its writes while a batch is open and writes the files when it closes. On `TaskStore` (the enum of
known stores) rather than on `Store`, because the DAOs are generic (`impl Dao`) and need the concrete store.

**The alternative** is a batch object handing out its own DAOs (`store.batch(|b| b.task_dao().update(..))`). It
makes "inside a batch" visible in the types, but every store would need a second set of DAOs, or DAOs that know
whether a batch is open. I recommend the bracket.

### 3. The author: given when the store is opened

`write_as` goes. The store factory gets the actor with the configuration
(`StoreRegistry::open_store(key, config, author)`), as sidedb's handle takes its author when it is made
(`Database::with_author`). A project that changes actor opens its store again. That's cheap: nothing is read until
asked for.

**The alternative** is an author argument on each batch. A project's actor never changes within a command, so I
recommend opening with it.

### 4. The order of writes, and what a rerun does

A plan is written in this order, so a write that fails halfway leaves something a rerun completes:

1. **The project** (its settings, the next number on the files store): anything the other writes depend on.
2. **Sprints and releases** created or changed, before the tasks that name them.
3. **Tasks**: created, then updated, then removed. Within a status change, the task asked for comes first, then
   what follows from it (a duplicate closed with it).
4. **Sprints and releases deleted**, after no task names them.
5. **The local record** (claims), after the store, as today.

On `Conflict`, `retried` reads again and reruns the rule. The plan from a rerun holds only what still differs from
what is stored, so the writes that went through aren't repeated. The cases to check:

- **A status change with its duplicate:** the task done, then the duplicate. Stopped between them, the rerun sees the
  task done and writes only the duplicate.
- **Archiving:** on the files store, a move between collections, in one file write per file, as today. sidedb keeps
  no archive.
- **Settings with tasks** (a status's ID changed, which rewrites the tasks holding it): only the files store allows
  it, and its batch writes one file, so nothing is seen halfway. sidedb keeps a status's ID fixed
  (`StatusIdSupport::Fixed`), so a rename there is its label, the project alone.

### 5. atm's file lock on sidedb

sidedb serializes writes between processes itself ("a write is one transaction, and waits up to 5 seconds for
another process's"). atm's lock around `write_changes` kept two atm processes from interleaving their check and
writes. With each write checked against its record's version, an interleaving shows up as `Conflict` and a rerun.
So the lock can go. That is the sidedb store's own decision; the Store promises nothing about it.

## Questions for Hakan

1. The plan applied through the DAOs (§1), or rules calling the DAOs themselves?
2. The batch as a bracket on `TaskStore` (§2), or a batch object with its own DAOs?
3. The author given at open (§3), or per batch?
4. The order of writes (§4)?
5. sidedb drops atm's file lock (§5)?
