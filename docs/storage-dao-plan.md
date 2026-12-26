# Storage through DAOs: no whole reads

## Why

Since this repository moved to sidedb (ATM-1073), the dashboard is slow: a refresh takes 5–10 s, and the Inbox tab
shows its first item after more than 10 s. Measured on this repository:

| Request | Time |
|---|---|
| `api/projects` | 1.1 s |
| the tasks route, even with `limit=0` | 2–3 s |
| the CLI's full read | 135 ms |

The store isn't slow; the way atm uses it is:

- **Whole reads.** `Store::record()` (now `project_record()`), `list_tasks()` and `read()` hand out every task, and
  sidedb's store builds them by replaying its whole feed (`ItemSnapshot::refresh`).
- **Everything worked out from everything.** atm-lib derives every view (a page of tasks, a project's card, the inbox)
  from all tasks, where one query would do.
- **Nothing kept between requests.** The service opens the project and reads it whole for each request.

A page of tasks should be one query on an indexed field: `populate(db.search(filter))`.

## The design

### `Dao<T>`: one kind of record, read and written on its own

```rust
pub trait Dao<T> {
    type Id;
    type Position;
    fn create(&mut self, record: &T) -> Result<T>;
    fn read(&self, id: &Self::Id) -> Result<Option<T>>;
    fn update(&mut self, record: &T) -> Result<T>;
    fn delete(&mut self, id: &Self::Id) -> Result<()>;
    fn list(&self, query: &Query, after: Option<&Self::Position>) -> Result<Page<T, Self::Position>>;
}
```

- `create` and `update` return the record as stored: the store writes IDs and times.
- A record holds an optional ID, given by the store when it has none (a task), or by atm (a project's).
- `list` returns one page: its records and where the next one starts. The position is the store's own (sidedb's
  `Position`, a count for the stores filtered in memory), only good for the query it came from.
- One query type for every store, `record_query::Query`, on sidedb's model: `eq`, `one_of` and `empty` conditions,
  all of them met; an order of fields; a page size. A list field passes when one of its elements does.
- DAOs are bound statically, never `dyn Dao`: each store has its own (`SidedbTaskDao`, `JsonGitTaskDao`,
  `MemoryTaskDao`, …), and callers know only the trait.

### The records and their DAOs

| Record | Type | DAO |
|---|---|---|
| A task, working or archived | `Task` | the task DAO; archived tasks are a condition on its place, not a DAO of their own |
| The project and its whole vocabulary: statuses, types, priorities, labels, components | `Project` | the project DAO |
| A sprint | `Sprint` | the sprint DAO |
| A release | `Release` | the release DAO |

`Project` holds no tasks, sprints or releases. sidedb keeps statuses as items of their own: its project DAO reads and
writes them with the project item, as one record. A project isn't deleted through its own task data: the project
DAO's `delete` refuses.

### `TaskStore`: the known stores, statically

atm-lib holds a `TaskStore`, an enum of the stores atm has (`JsonGit`, `Sidedb`, `Memory`), in place of
`Box<dyn Store>`. It hands out each store's DAOs through one generic enum, `StoreVariant<J, S, M>`, which implements
`Dao<T>` by passing each call to its arm, and is also the position (a position from another arm is refused).
`crates/atm-db/src/task_store.rs` is the one file outside sidedb's module that names it, the one entry in the
`sidedb-stays-in-its-module` rule's ignores.

The store registry's factories return a `TaskStore`. The plain `MemoryStore` is only the data behind the shared memory
store, whose opening is the `Memory` arm.

### `StoreView`: one collection, nothing else

A `StoreView` is a store and a collection (ADR-020), and nothing more: nothing cached, everything passed through, and
its task DAO's `list` adds the condition on the collection.

### The `Store` trait, at the end

A few methods (sync, subscribe, stamp, doctor, …) and the DAO methods. `Store::doctor()` reports what is wrong with the
storage itself (a malformed file and where, a sync failing); atm's doctor runs its own checks on top of it.

## Where it stands

Done, uncommitted: the `Dao` trait and `record_query`; the task and project DAOs of the three stores; `TaskStore` and
`StoreVariant`; `StoreView` as above; `Store::doctor()` in place of `raw()`; `ProjectInfo` renamed `Project`. atm-db
doesn't build yet: the old whole-read methods are deleted from the trait and their callers not moved.

## The tasks

### Foundation

1. **`Project` owns the vocabulary.** `Project` loses `sprints`, `releases` and the legacy `phases`; the sidedb
   project DAO reads and writes the status items with the project item; an update writes the project as given. Unit
   tests for the three project DAOs.
2. **The sprint and release DAOs** in the three stores, on `TaskStore` and `Store`, with unit tests.
3. **Archived tasks** as a condition of the task DAO in the three stores, with unit tests.
4. **Tests of what is built:** the in-memory listing, `StoreVariant` (a position from another store refused),
   `StoreView`'s collection condition, the memory DAOs.
5. **atm-lib's `Project` owns the `TaskStore`** and hands out a `StoreView` of the collection it is on; switching
   collections changes the view's collection; the actor is set once, on the store; `task_dao()` and `project_dao()`.

### The fix

6. **Measure first:** `api/projects`, the tasks route (`limit=0` and a page) and the Inbox tab's first item, against
   the numbers above, again after each of 7 to 9.
7. **The tasks route:** a page is one task DAO `list` with the filter, order, page size and position, and the
   project from the project DAO; no whole read, nothing worked out from every task.
8. **`api/projects`:** a project's card from the project DAO and the store's counts, reading no task.
9. **The Inbox tab:** a page from the inbox view's task DAO.

### No whole reads left

10. **The read callers** on the DAOs: status, summary, stats, the sprint views, the snapshot, the rest of query, the
    commit's key and names, and the settings-only callers (workflow, logo, repository, the project's ID and key).
11. **The writes** on the DAOs: `changes/scope.rs`'s whole snapshot becomes reads of the tasks named and DAO updates;
    settings changes through the project DAO.
12. **`atm doctor`** on `Store::doctor()` and paged reads; archive and convert, which read everything by nature, paged.
13. **The `Store` trait shrunk:** `project_record`, `settings_record`, `get_task`, the derived-read defaults and
    `ItemSnapshot::refresh` (sidedb's whole-feed replay) deleted.
14. **The tests reading the whole record** (about 45) read through the DAOs, with one shared helper.

7, 8 and 9 can start once 5 is done, apart from each other and from 10 to 14.
