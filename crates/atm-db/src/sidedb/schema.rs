use atm_common::project::TermEntry;
use atm_common::task_page::TaskOrder;
use atm_common::{Project, Release, Sprint, Task, field_names};
use sidedb::{Aggregate, Database, EventRule, FieldType, KindSchema, Lens, SchemaChange, SortKey};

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

#[cfg(test)]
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

const META_LISTS: [&str; 3] = ["statuses", "sprints", "releases"];

const TEXT_FIELDS: [&str; 1] = ["description"];

const TASK_INDEXED: [&str; 7] = [
    "id",
    "number",
    "status",
    "sprint",
    "type",
    "priority",
    "started_by",
];

const TASK_SEARCHED: [&str; 2] = atm_common::search::SEARCHED_FIELDS;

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

fn text_or_none(field: &str) -> String {
    format!(
        "has(item.fields.{field}) && type(item.fields.{field}) == string ? item.fields.{field} : null"
    )
}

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
    owned(field_names::<Task>(), &[COLLECTION, KEY])
}

/// The project item's fields: those atm's settings type, but those that are items of their own.
#[must_use]
pub fn project_fields() -> Vec<String> {
    owned(field_names::<Project>(), &META_LISTS)
}

#[cfg(test)]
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

/// A task's commits, every one recorded on it (ATM-1304): a field of the sixth version, as a database's first version
/// can't change.
pub const COMMITS: &str = "commits";

/// A task's fields' clocks (ADR-022): a field of the ninth version, written until the tenth's stamps keep them.
pub const CLOCKS: &str = "clocks";

/// When a task was deleted (ADR-022): a field of the ninth version.
pub const DELETED: &str = "deleted";

const LATER_TASK_FIELDS: [&str; 3] = [COMMITS, CLOCKS, DELETED];

fn task_kind() -> KindSchema {
    let mut kind = KindSchema::new();
    for field in task_fields()
        .into_iter()
        .filter(|f| !LATER_TASK_FIELDS.contains(&f.as_str()))
    {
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

const OF_TASKS: &str = "has(item.fields.collection) && item.fields.collection == 'tasks'";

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
    let fields: Vec<String> = listed_fields(SPRINT)
        .into_iter()
        .filter(|f| f != MANUAL_ORDER)
        .collect();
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
    let fields: Vec<String> = listed_fields(kind)
        .into_iter()
        .filter(|f| f != MANUAL_ORDER)
        .collect();
    let mut schema = scalars(KindSchema::new(), &fields)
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

/// A task's priority's place in the project's vocabulary, the default's for none (`Task::priority_rank`): a field the
/// store writes beside the task's own, as the rank moves with the vocabulary, which a derived value can't read.
pub const RANK: &str = "rank";
/// A task's status's ID, derived from the `{id, kind}` the store holds ([`TASK_STATUS`]).
pub const STATUS_ID: &str = "status_id";
/// A task's status's kind, derived the same way.
pub const STATUS_KIND: &str = "status_kind";
/// Whether sidedb derives a task ready ([`READY`]).
pub const READY_FIELD: &str = "ready";
/// A task's number, its key's.
pub const NUMBER: &str = "number";
/// Whether a to-do task's readiness is atm's rules' to judge, not [`READY`]'s ([`READY_UNSURE`]).
pub const READY_UNSURE_FIELD: &str = "ready_unsure";

/// A to-do task whose readiness [`READY`] can't tell as atm's rules do (`rules::unfinished_dependencies`): it depends on
/// another project's task (`<project id>:<UUID>`, looked up there), on one the project doesn't have (no link to it:
/// missing for the rules, met for sidedb), or on a skipped one (met only as a done task's duplicate). A page that
/// reads readiness is the store's to answer only while no task is one of these.
pub const READY_UNSURE: &str = "has(item.fields.status) && type(item.fields.status) == map && \
    has(item.fields.status.kind) && item.fields.status.kind == 'todo' && \
    has(item.fields.dependencies) && type(item.fields.dependencies) == list && \
    (item.fields.dependencies.exists(d, type(d) == string && d.contains(':')) || \
    item.fields.dependencies.filter(d, type(d) == string && !d.contains(':')).size() != \
    neighbors.filter(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted).size() || \
    neighbors.exists(n, n.edge.rel == 'depends_on' && n.edge.from == item.id && !n.item.deleted && \
    has(n.item.fields.status) && has(n.item.fields.status.kind) && n.item.fields.status.kind == 'skipped'))";

fn status_part(part: &str) -> String {
    format!(
        "has(item.fields.{TASK_STATUS}) && type(item.fields.{TASK_STATUS}) == map && \
         has(item.fields.{TASK_STATUS}.{part}) ? item.fields.{TASK_STATUS}.{part} : null"
    )
}

/// The keys sidedb orders a page of tasks by in `order` (ATM-1251), each ending in the task's number, as atm's ties keep
/// the order tasks were added in; none for an unmigrated project's `Phase`, which atm-lib orders in memory. A time is
/// atm's text, `YYYY-MM-DDTHH:MM:SSZ`, which sorts as the times do.
#[must_use]
pub fn order_keys(order: TaskOrder) -> Option<Vec<SortKey>> {
    let latest = |field: &str| vec![SortKey::descending(field), NUMBER.into()];
    Some(match order {
        TaskOrder::Key => vec![NUMBER.into()],
        TaskOrder::Priority => vec![RANK.into(), NUMBER.into()],
        TaskOrder::ReadyFirst => vec![SortKey::descending(READY_FIELD), RANK.into(), NUMBER.into()],
        TaskOrder::RecentlyStarted => latest("started_at"),
        TaskOrder::RecentlyCompleted => latest("completed_at"),
        TaskOrder::RecentlyUpdated => latest("updated_at"),
        TaskOrder::RecentlyCreated => latest("created_at"),
        TaskOrder::Phase => return None,
    })
}

/// Every order sidedb answers, by atm's name for it.
pub const PAGE_ORDERS: [TaskOrder; 7] = [
    TaskOrder::Key,
    TaskOrder::Priority,
    TaskOrder::ReadyFirst,
    TaskOrder::RecentlyStarted,
    TaskOrder::RecentlyCompleted,
    TaskOrder::RecentlyUpdated,
    TaskOrder::RecentlyCreated,
];

/// The task fields that name another task, for its backlinks (ATM-1254): the tasks naming one are found by these,
/// indexed by their elements.
pub const NAMING_FIELDS: [&str; 3] = ["dependencies", "related", "duplicate_of"];

const PAGE_INDEXED: [&str; 9] = [
    "labels",
    "components",
    "started_at",
    "completed_at",
    "updated_at",
    "created_at",
    NAMING_FIELDS[0],
    NAMING_FIELDS[1],
    NAMING_FIELDS[2],
];

/// The third version, from the search lens's (ATM-1251): what a page of tasks is filtered and ordered by, indexed, so
/// sidedb answers a page, its count and its tallies. Labels and components found by their elements; the status's ID and
/// kind derived; the rank the store writes; whether a task's readiness is the rules' ([`READY_UNSURE`]); an index for
/// each of [`PAGE_ORDERS`]. A sidedb before 0.6 reads a database at this version and never writes it (it can't read
/// `index_by`).
#[must_use]
pub fn page_lens() -> Lens {
    let mut lens = Lens::new()
        .add_field(TASK, RANK, FieldType::Scalar, None)
        .derive(TASK, STATUS_ID, &status_part("id"))
        .derive(TASK, STATUS_KIND, &status_part("kind"))
        .derive(TASK, READY_UNSURE_FIELD, READY_UNSURE);
    for field in PAGE_INDEXED {
        lens = lens.index(TASK, field);
    }
    for keys in PAGE_ORDERS.into_iter().filter_map(order_keys) {
        lens = lens.index_by(TASK, keys);
    }
    lens
}

/// The fourth version, from the page lens's (ATM-1289): a task's release and what it was made from indexed, so a
/// release's rename finds the tasks holding it, and an inbox item the tasks made from it, without reading every task.
#[must_use]
pub fn holders_lens() -> Lens {
    Lens::new().index(TASK, "release").index(TASK, "from")
}

/// A task's earlier keys and IDs.
pub const ALIASES: &str = "aliases";

/// The fifth version, from the holders lens's (ATM-1311): a task's aliases indexed by their elements, so a review's old
/// key finds the tasks that held it without reading every task.
#[must_use]
pub fn aliases_lens() -> Lens {
    Lens::new().index(TASK, ALIASES)
}

/// The sixth version, from the aliases lens's (ATM-1304): a task's commits.
#[must_use]
pub fn commits_lens() -> Lens {
    Lens::new().add_field(TASK, COMMITS, FieldType::Scalar, None)
}

/// A sprint's place among the sprints put in order by hand (ATM-1341): a field of the seventh version.
pub const MANUAL_ORDER: &str = "manual_order";

/// The seventh version, from the commits lens's (ATM-1341): a sprint's manual order.
#[must_use]
pub fn manual_order_lens() -> Lens {
    Lens::new().add_field(SPRINT, MANUAL_ORDER, FieldType::Scalar, None)
}

/// The eighth version, from the sprints' manual order's (ATM-1388): a release's manual order.
#[must_use]
pub fn release_order_lens() -> Lens {
    Lens::new().add_field(RELEASE, MANUAL_ORDER, FieldType::Scalar, None)
}

/// The ninth version, from the releases' manual order's (ATM-1436): a task's fields' clocks and its deletion.
#[must_use]
pub fn clocks_lens() -> Lens {
    Lens::new()
        .add_field(TASK, CLOCKS, FieldType::Scalar, None)
        .add_field(TASK, DELETED, FieldType::Scalar, None)
}

/// The tenth version, from the clocks lens's (ATM-1457): beside each task field with a clock, its stamp, holding its
/// value and its clock, the later of two kept by [`stamp_rule`](super::stamp::stamp_rule); beside each list only ever
/// added to, a list field its new entries are pushed to.
#[must_use]
pub fn stamps_lens() -> Lens {
    let rule = super::stamp::stamp_rule();
    let mut lens = Lens::new();
    for field in super::stamp::STAMPED.iter() {
        lens = lens
            .add_field(TASK, &field.stamp, FieldType::Scalar, None)
            .resolve(TASK, &field.stamp, &rule);
        if let Some(added) = &field.added {
            lens = lens.add_field(TASK, added, FieldType::List, None);
        }
    }
    lens
}

/// The eleventh version, from the stamps lens's (ATM-1458): a task's deletion indexed, as every read leaves a deleted
/// task out.
#[must_use]
pub fn deleted_lens() -> Lens {
    Lens::new().index(TASK, DELETED)
}

const VERSIONS: usize = 11;

/// `db`'s schema brought to atm's latest version: each lens from the version before it, from the database's first,
/// which names it the same on every replica, so a version the database keeps already adds nothing. A database with
/// all of atm's versions is left as it is, unwritten.
///
/// A database with one head is left as it is once it has them all. One with several is walked again, as a version it
/// keeps adds nothing: a stamps version on the clocks version that isn't this atm's, as an atm built while the stamps
/// lens was still changing wrote, gets the deleted index on top of it, so the tasks written at it are read (IN-87).
///
/// # Errors
/// The schema can't be listed or read, has no first version, or refuses a lens.
pub fn upgrade(db: &Database) -> atm_common::Result<()> {
    let failed = |e: sidedb::Error| super::failed(&e);
    let versions = db
        .schema()
        .list()
        .map_err(failed)?
        .collect::<sidedb::Result<Vec<_>>>()
        .map_err(failed)?;
    if versions.is_empty()
        || versions.len() >= VERSIONS && versions.iter().filter(|v| v.head).count() == 1
    {
        return Ok(());
    }
    let Some(first) = versions.iter().find(|v| v.parent.is_none()) else {
        return Err(atm_common::Error::failed(
            "its schema versions have no first one, so it isn't a database atm made",
        ));
    };
    let update = |lens: Lens, parent: sidedb::VersionId| {
        db.schema()
            .update(&SchemaChange::new(lens).parent(parent))
            .map_err(failed)
    };
    let before_stamps = [
        search_lens(),
        page_lens(),
        holders_lens(),
        aliases_lens(),
        commits_lens(),
        manual_order_lens(),
        release_order_lens(),
        clocks_lens(),
    ];
    let mut clocks = first.id.clone();
    for lens in before_stamps {
        clocks = update(lens, clocks)?;
    }
    let stamps = update(stamps_lens(), clocks.clone())?;
    update(deleted_lens(), stamps.clone())?;
    let followed: std::collections::HashSet<_> =
        versions.iter().filter_map(|v| v.parent.clone()).collect();
    for other in versions.iter().filter(|v| {
        v.parent.as_ref() == Some(&clocks) && v.id != stamps && !followed.contains(&v.id)
    }) {
        update(deleted_lens(), other.id.clone())?;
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
