//! atm's data model as sidedb's schema (ADR-017 §3), built from atm's types (atm-common's records, the one source):
//! each field a task, the meta, a sprint, a release and a status type is a field of its kind. The
//! store keeps a few fields of its own beside them ([`EXTRA`], [`PLACE`], [`KEY`], [`COLLECTION`], [`OPEN_ISSUES`],
//! [`EVENT_TIMES`]), which are never part of what atm reads back, and holds a task's status with its kind
//! ([`TASK_STATUS`]), for its rules and the merge's ([`status_rule`]). A change to the data model is a lens from the
//! version before.

use atm_common::project_info::TermEntry;
use atm_common::{ProjectInfo, Release, Sprint, Task, field_names};
use sidedb::{Aggregate, Database, EventRule, FieldType, KindSchema, Lens, Schema, SchemaChange};

/// The project's settings and vocabularies: one item, its fields the meta's (but its statuses, sprints and releases).
pub const PROJECT: &str = "project";
/// A status of the project's vocabulary: an item of its own, so a renamed label touches no task.
pub const STATUS: &str = "status";
/// A sprint, which keeps its tasks' counts by status kind as aggregates.
pub const SPRINT: &str = "sprint";
/// A release.
pub const RELEASE: &str = "release";
/// A task.
pub const TASK: &str = "task";

/// The kinds whose items are matched by their `id` field, in the order the record lists them.
pub const LISTED: [&str; 3] = [STATUS, SPRINT, RELEASE];

/// What an item holds that its kind's schema doesn't name, kept whole as a map (a task file's unknown fields).
pub const EXTRA: &str = "extra";
/// An item's place among its kind's (statuses, sprints and releases are listed in order).
pub const PLACE: &str = "place";
/// A task's status, held as `{id, kind}` (ADR-017 §3, design §2.1): its kind beside its ID, so the rules sidedb derives
/// and the merge's rule read the kind, whatever the project names its statuses. atm reads back the ID alone.
pub const TASK_STATUS: &str = "status";
/// Who works on a task now, `{who, since}` (ADR-017 §4), settled by [`worker_rule`] when taken on two replicas apart.
pub const TASK_WORKER: &str = "worker";
/// A task's key (the project's key prefix and its number), to find it by.
pub const KEY: &str = "key";
/// The collection an item is of (ADR-019, the inbox as a task store §8): `tasks`, or `inbox`.
pub const COLLECTION: &str = "collection";
/// How many of a task's conversation threads are open issues, by atm's own rule (`Task::threads`): CEL sees no order
/// in a list, and the rule needs the comments' order (the latest that ticks or unticks *Issue* decides).
pub const OPEN_ISSUES: &str = "open_issues";

/// A task's link to each task it depends on.
pub const DEPENDS_ON: &str = "depends_on";
/// A task's link to its sprint.
pub const IN: &str = "in";
/// A task's link to each task it was made from (its `from`, the inbox as a task store §4.2): an inbox item, or a task it
/// was split from, in either collection, so the item's tasks are read from the link's other end.
pub const FROM: &str = "from";

/// The fields the store writes beside a task's own.
pub const TASK_STORE_FIELDS: [&str; 4] = [KEY, COLLECTION, OPEN_ISSUES, EVENT_TIMES];

/// The meta's properties that are items of their own.
const META_LISTS: [&str; 3] = ["statuses", "sprints", "releases"];

/// A task's fields merged character by character; every other field is kept whole.
const TEXT_FIELDS: [&str; 1] = ["description"];

/// A task's fields atm filters on (worked on: its starter's, until owner and worker are fields, A7).
const TASK_INDEXED: [&str; 7] = [
    "id",
    "number",
    "status",
    "sprint",
    "type",
    "priority",
    "started_by",
];

/// A task's fields searched for words: those every store searches (ATM-1166).
const TASK_SEARCHED: [&str; 2] = atm_common::search::SEARCHED_FIELDS;

/// A status kind a task is finished in.
const FINISHED: &str = "['done', 'skipped']";

/// A task is ready when it is to do and every task it depends on (that the project has) is done (atm-common's rule,
/// for the tasks the store links).
pub const READY: &str = "has(item.fields.status) && has(item.fields.status.kind) && \
    item.fields.status.kind == 'todo' && \
    !neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && has(n.item.fields.status.kind) && n.item.fields.status.kind == 'done'))";

/// A task waits when it is to do and a task it depends on isn't done.
pub const WAITING: &str = "has(item.fields.status) && has(item.fields.status.kind) && \
    item.fields.status.kind == 'todo' && \
    neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && has(n.item.fields.status.kind) && n.item.fields.status.kind == 'done'))";

/// A task is blocked when its status is of the blocked kind, or it is to do and waits on a task it depends on (atm's
/// `--blocked` filter).
pub const BLOCKED: &str = "has(item.fields.status) && has(item.fields.status.kind) && \
    (item.fields.status.kind == 'blocked' || (item.fields.status.kind == 'todo' && \
    neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    !(has(n.item.fields.status) && has(n.item.fields.status.kind) && n.item.fields.status.kind == 'done'))))";

/// How far along each status kind is, for the merge's rule: a finish (done or skipped) is furthest. The blocked kind
/// has no place: blocked against anything is a person's to settle (ADR-012 §6).
const KIND_RANKS: &str = "{'todo': 0, 'active': 1, 'review': 2, 'done': 3, 'skipped': 3}";

/// The merge's rule for a task's status written on two replicas apart (ADR-012 §6, design §2.3): the further kind along
/// wins. Null, for a person to settle, when a value's kind has no rank (blocked, or none) or the furthest values differ
/// (two statuses of one kind, done against skipped). The same expression in every project: it reads kinds, never the
/// project's statuses.
#[must_use]
pub fn status_rule() -> String {
    let ranked = format!("has(v.kind) && v.kind in {KIND_RANKS}");
    let furthest =
        format!("values.filter(v, values.all(w, {KIND_RANKS}[w.kind] <= {KIND_RANKS}[v.kind]))");
    format!(
        "values.all(v, {ranked}) && {furthest}.all(t, t.id == {furthest}[0].id) ? {furthest}[0] : null"
    )
}

/// The merge's rule for a task's worker taken on two replicas apart (ADR-017 §4, ATM-1085): the earliest take wins, the
/// same on every replica; on one second, the first by name. atm writes a time in whole seconds, `YYYY-MM-DDTHH:MM:SSZ`,
/// so its text sorts as the times do. A side that let the worker go (back to do, finished) has none: the take kept
/// is the other's, and the status's own rule says where the task is.
#[must_use]
pub fn worker_rule() -> String {
    let takes = "values.filter(v, v != null && type(v) == map && has(v.since) && has(v.who) && \
        type(v.since) == string && type(v.who) == string)";
    let earliest = format!(
        "{takes}.filter(v, {takes}.all(w, v.since < w.since || (v.since == w.since && v.who <= w.who)))"
    );
    format!("{takes}.size() == 0 ? null : {earliest}[0]")
}

/// The times of a task's events, each in milliseconds since the Unix epoch, by the event's name: what sidedb's event
/// rules read, as CEL can't read a time from text (it has no `timestamp()` there).
pub const EVENT_TIMES: &str = "event_times";

/// The events a task yields (ADR-017 §3: what the stats, timeline and agents views count), each named after what
/// happened, at the time the task records for it ([`EVENT_TIMES`]), by who it records (its field, when it has one),
/// grouped by its sprint. A task yields each once, at its latest time: a task started again moves its `started` event.
pub const TASK_EVENTS: [(&str, Option<&str>); 4] = [
    ("created", Some("created_by")),
    ("started", Some("started_by")),
    ("done", Some("completed_by")),
    ("skipped", None),
];

/// A task's text field `field` for an event, or none.
fn text_or_none(field: &str) -> String {
    format!(
        "has(item.fields.{field}) && type(item.fields.{field}) == string ? item.fields.{field} : null"
    )
}

/// The event `event` of [`TASK_EVENTS`], by its actor field `by`, as sidedb derives it.
fn task_event(event: &str, by: Option<&str>) -> EventRule {
    let rule = EventRule::new(
        format!("has(item.fields.{EVENT_TIMES}) && '{event}' in item.fields.{EVENT_TIMES}"),
        format!("item.fields.{EVENT_TIMES}['{event}']"),
    )
    .subject(text_or_none("name"))
    .group(text_or_none("sprint"));
    match by {
        Some(by) => rule.actor(text_or_none(by)),
        None => rule,
    }
}

/// `fields` as a list the store owns, but those in `left_out`.
fn owned(fields: &[&str], left_out: &[&str]) -> Vec<String> {
    fields
        .iter()
        .filter(|f| !left_out.contains(f))
        .map(|f| (*f).to_owned())
        .collect()
}

/// A task's own fields: those atm's task types.
#[must_use]
pub fn task_fields() -> Vec<String> {
    // Its collection and key are the store's own fields ([`COLLECTION`], [`KEY`]), written from where it is
    owned(field_names::<Task>(), &[COLLECTION, KEY])
}

/// The project item's fields: those atm's settings type, but those that are items of their own.
#[must_use]
pub fn project_fields() -> Vec<String> {
    owned(field_names::<ProjectInfo>(), &META_LISTS)
}

/// The meta's list that holds `kind`'s items, by its property name.
#[must_use]
pub fn meta_list(kind: &str) -> &'static str {
    match kind {
        STATUS => "statuses",
        SPRINT => "sprints",
        _ => "releases",
    }
}

/// The fields of a status, a sprint or a release: those atm's type of it types.
#[must_use]
pub fn listed_fields(kind: &str) -> Vec<String> {
    let fields = match kind {
        STATUS => field_names::<TermEntry>(),
        SPRINT => field_names::<Sprint>(),
        _ => field_names::<Release>(),
    };
    owned(fields, &[])
}

/// Whether a task's field is text, merged character by character.
#[must_use]
pub fn is_text(field: &str) -> bool {
    TEXT_FIELDS.contains(&field)
}

fn scalars(kind: KindSchema, fields: &[String]) -> KindSchema {
    fields
        .iter()
        .fold(kind, |kind, f| kind.field(f.as_str(), FieldType::Scalar))
}

fn task_kind() -> KindSchema {
    let mut kind = KindSchema::new();
    for field in task_fields() {
        let kind_of = if is_text(&field) {
            FieldType::Text
        } else {
            FieldType::Scalar
        };
        kind = kind.field(field, kind_of);
    }
    kind = scalars(kind, &[EXTRA.into()]);
    for field in TASK_STORE_FIELDS {
        kind = kind.field(field, FieldType::Scalar).index(field);
    }
    for field in TASK_INDEXED {
        kind = kind.index(field);
    }
    for field in TASK_SEARCHED {
        kind = kind.search(field);
    }
    kind = kind
        .resolve(TASK_STATUS, status_rule())
        .resolve(TASK_WORKER, worker_rule())
        .link(DEPENDS_ON, [TASK])
        .link(IN, [SPRINT])
        .link(FROM, [TASK])
        .derived("ready", READY)
        .derived("waiting", WAITING)
        .derived("blocked", BLOCKED);
    for (event, by) in TASK_EVENTS {
        kind = kind.event(event, task_event(event, by));
    }
    kind
}

/// A task of the `tasks` collection: the only one a sprint counts (an inbox item has no sprint, ADR-019's policy).
const OF_TASKS: &str = "has(item.fields.collection) && item.fields.collection == 'tasks'";

/// A sprint's count of its tasks (linking to it by `in`) whose status kind is one of `kinds` (all, with none).
fn sprint_count(kinds: &[&str]) -> Aggregate {
    let count = Aggregate::count(TASK, IN);
    if kinds.is_empty() {
        return count.when(OF_TASKS);
    }
    let listed: Vec<String> = kinds.iter().map(|k| format!("'{k}'")).collect();
    count.when(format!(
        "{OF_TASKS} && has(item.fields.status) && has(item.fields.status.kind) && \
         item.fields.status.kind in [{}]",
        listed.join(", ")
    ))
}

fn sprint_kind() -> KindSchema {
    let fields = listed_fields(SPRINT);
    scalars(KindSchema::new(), &fields)
        .field(EXTRA, FieldType::Scalar)
        .field(PLACE, FieldType::Scalar)
        .index("id")
        .index("state")
        .aggregate("tasks", sprint_count(&[]))
        .aggregate("todo", sprint_count(&["todo"]))
        .aggregate("active", sprint_count(&["active"]))
        .aggregate("review", sprint_count(&["review"]))
        .aggregate("blocked", sprint_count(&["blocked"]))
        .aggregate("done", sprint_count(&["done"]))
        .aggregate("skipped", sprint_count(&["skipped"]))
        .aggregate(
            "open",
            Aggregate::count(TASK, IN).when(format!(
                "{OF_TASKS} && !(has(item.fields.status) && has(item.fields.status.kind) && \
                 item.fields.status.kind in {FINISHED})"
            )),
        )
}

fn listed_kind(kind: &str) -> KindSchema {
    let mut schema = scalars(KindSchema::new(), &listed_fields(kind))
        .field(EXTRA, FieldType::Scalar)
        .field(PLACE, FieldType::Scalar)
        .index("id");
    if kind == STATUS {
        schema = schema
            .field(COLLECTION, FieldType::Scalar)
            .index(COLLECTION);
    }
    schema
}

/// The second version, from the first (ATM-1229): a task's labels searched, and its notes by their text. A sidedb before
/// 0.5 reads a database at this version and never writes it (it can't read `search_entries`).
#[must_use]
pub fn search_lens() -> Lens {
    let (notes, text) = atm_common::search::SEARCHED_ENTRIES;
    Lens::new()
        .search(TASK, atm_common::search::SEARCHED_LIST)
        .search_entries(TASK, notes, text)
}

/// `db`'s schema brought to atm's latest version: each lens from the database's first version, which names it the same
/// on every replica, so a version the database keeps already adds nothing.
///
/// # Errors
/// sidedb's: the schema can't be listed, or refuses the lens.
pub fn upgrade(db: &impl Database) -> sidedb::Result<()> {
    let first = db
        .schema()
        .list()?
        .filter_map(std::result::Result::ok)
        .find(|v| v.parent.is_none());
    if let Some(first) = first {
        db.schema()
            .update(&SchemaChange::new(search_lens()).parent(first.id))?;
    }
    Ok(())
}

/// atm's schema, the first version: what a new database is created with.
#[must_use]
pub fn schema() -> SchemaChange {
    let project = scalars(KindSchema::new(), &project_fields()).field(EXTRA, FieldType::Scalar);
    SchemaChange::first()
        .kind(PROJECT, project)
        .kind(STATUS, listed_kind(STATUS))
        .kind(SPRINT, sprint_kind())
        .kind(RELEASE, listed_kind(RELEASE))
        .kind(TASK, task_kind())
}

#[cfg(test)]
mod tests;
