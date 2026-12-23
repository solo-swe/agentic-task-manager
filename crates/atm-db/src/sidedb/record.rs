//! A project's items and its record (ADR-017 §3, ATM-1081). The store keeps each item as what it is
//! ([`ProjectItem`]): the project's settings, a status, a sprint, a release or a task, each decoded from sidedb's item
//! against the schema. The record atm-lib's rules read is assembled from them ([`ProjectItems::record`]). A changed
//! record is written back item by item ([`ProjectItems::plan`]): an item is encoded and compared field by field only
//! when its value changed, so a change writes only what it changed.
//!
//! - The settings are one `project` item. Its statuses, sprints and releases are items of their own, each with its place.
//! - A task is a `task` item: its own fields, what its schema doesn't know in [`schema::EXTRA`], and the store's own
//!   fields (its status kind, key and collection). It is linked to the tasks it depends on and to its sprint.
//! - Tasks are listed in the order they were created (their items' IDs).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use atm_common::project_info::TermEntry;
use atm_common::project_record::VocabList;
use atm_common::{
    Collection, Error, ProjectInfo, ProjectRecord, Release, Result, Source, Sprint, Task,
    TaskReference, Vocabulary,
};
use serde::de::DeserializeOwned;
use serde::{Serialize, Serializer};
use sidedb::{ItemId, LinkId, Scalar};

use super::scalar::{field_scalar, from_fields, from_scalar, to_scalar};
use super::schema::{
    self, COLLECTION, DEPENDS_ON, EVENT_TIMES, EXTRA, FROM, IN, KEY, OPEN_ISSUES, PLACE, PROJECT,
    RELEASE, SPRINT, STATUS, TASK, TASK_STATUS,
};

/// The fields each kind's schema names, read from atm's JSON Schemas once.
static TASK_FIELDS: LazyLock<Vec<String>> = LazyLock::new(schema::task_fields);
static PROJECT_FIELDS: LazyLock<Vec<String>> = LazyLock::new(schema::project_fields);
static STATUS_FIELDS: LazyLock<Vec<String>> = LazyLock::new(|| schema::listed_fields(STATUS));
static SPRINT_FIELDS: LazyLock<Vec<String>> = LazyLock::new(|| schema::listed_fields(SPRINT));
static RELEASE_FIELDS: LazyLock<Vec<String>> = LazyLock::new(|| schema::listed_fields(RELEASE));

/// One of an item's links.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredLink {
    pub id: LinkId,
    pub rel: String,
    pub target: ItemId,
}

/// An entry of one of the project's lists, with its place among them.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed<T> {
    pub place: i64,
    pub entry: T,
}

/// A task, with its links as they are stored (their IDs, to take one away).
#[derive(Debug, Clone, PartialEq)]
pub struct TaskItem {
    pub task: Task,
    pub links: Vec<StoredLink>,
}

/// An item the store holds, as what it is.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectItem {
    /// The project's settings, but its statuses, sprints and releases.
    Project(Box<ProjectInfo>),
    Status(Placed<TermEntry>),
    Sprint(Placed<Sprint>),
    Release(Placed<Release>),
    Task(Box<TaskItem>),
}

/// An item by its kind and the ID atm knows it by (a task's, a status's, a sprint's or a release's `id`; the project
/// item's is empty).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemName {
    pub kind: &'static str,
    pub id: String,
}

impl ItemName {
    fn of(kind: &'static str, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

impl ProjectItem {
    /// Its name; none for an entry or a task without an ID, which the store can't key.
    fn name(&self) -> Option<ItemName> {
        match self {
            Self::Project(_) => Some(ItemName::of(PROJECT, "")),
            Self::Status(status) => status.entry.id().map(|id| ItemName::of(STATUS, id)),
            Self::Sprint(sprint) => Some(ItemName::of(SPRINT, sprint.entry.id().as_str())),
            Self::Release(release) => Some(ItemName::of(RELEASE, release.entry.id().as_str())),
            Self::Task(item) => item.task.id().map(|id| ItemName::of(TASK, id.as_str())),
        }
    }
}

/// The value `fields` hold, those `known` names in their order and then what is kept in [`EXTRA`], as `T` reads them;
/// none when they make no `T` (a sprint without its ID).
fn typed<T: DeserializeOwned>(fields: &BTreeMap<String, Scalar>, known: &[String]) -> Option<T> {
    let mut object: Vec<(&str, &Scalar)> = known
        .iter()
        .filter_map(|field| Some((field.as_str(), fields.get(field)?)))
        .collect();
    if let Some(Scalar::Map(extra)) = fields.get(EXTRA) {
        for (name, value) in extra {
            if !object.iter().any(|(held, _)| held == name) {
                object.push((name, value));
            }
        }
    }
    from_fields(object).ok()
}

/// A task's fields with its status as atm reads it: the ID of the `{id, kind}` the store holds ([`TASK_STATUS`]).
fn with_status_id(fields: &BTreeMap<String, Scalar>) -> BTreeMap<String, Scalar> {
    let mut fields = fields.clone();
    if let Some(Scalar::Map(status)) = fields.get(TASK_STATUS)
        && let Some(id) = status.get("id").cloned()
    {
        fields.insert(TASK_STATUS.into(), id);
    }
    fields
}

/// An item of `kind`, from its fields and its links, as what it is. None for a kind atm doesn't know, or an entry or a
/// task without an ID: the next write deletes it.
#[must_use]
pub fn decode(
    kind: &str,
    fields: &BTreeMap<String, Scalar>,
    links: Vec<StoredLink>,
) -> Option<ProjectItem> {
    let place = match fields.get(PLACE) {
        Some(Scalar::Int(place)) => *place,
        _ => 0,
    };
    let item = match kind {
        PROJECT => ProjectItem::Project(Box::new(typed(fields, &PROJECT_FIELDS)?)),
        STATUS => ProjectItem::Status(Placed {
            place,
            entry: typed(fields, &STATUS_FIELDS)?,
        }),
        SPRINT => ProjectItem::Sprint(Placed {
            place,
            entry: typed(fields, &SPRINT_FIELDS)?,
        }),
        RELEASE => ProjectItem::Release(Placed {
            place,
            entry: typed(fields, &RELEASE_FIELDS)?,
        }),
        TASK => ProjectItem::Task(Box::new(TaskItem {
            task: typed(&with_status_id(fields), &TASK_FIELDS)?,
            links,
        })),
        _ => return None,
    };
    item.name().is_some().then_some(item)
}

/// The collection an item of `kind` with these fields is of (ADR-019): a task's, a status's and the settings' own
/// [`COLLECTION`] field, `tasks` where it has none (or one this atm can't read); a sprint and a release are the tasks'.
#[must_use]
pub fn collection_of(kind: &str, fields: &BTreeMap<String, Scalar>) -> Collection {
    match kind {
        TASK | STATUS | PROJECT => fields
            .get(COLLECTION)
            .and_then(|c| from_scalar(c).ok())
            .unwrap_or_default(),
        _ => Collection::Tasks,
    }
}

/// A sidedb item's collection and what it is ([`collection_of`], [`decode`]).
#[must_use]
pub fn decode_item(item: &sidedb::Item) -> (Collection, Option<ProjectItem>) {
    let fields: BTreeMap<String, Scalar> = item
        .fields()
        .map(|(name, value)| (name.to_string(), field_scalar(value)))
        .collect();
    let links = item
        .links()
        .map(|(id, link)| StoredLink {
            id,
            rel: link.rel.clone(),
            target: link.target,
        })
        .collect();
    let kind = item.kind().as_str();
    (collection_of(kind, &fields), decode(kind, &fields, links))
}

/// A value's fields as its item holds them: those `known` names, the rest in [`EXTRA`] (when there is any).
fn fields_of<T: Serialize>(value: &T, known: &[String]) -> BTreeMap<String, Scalar> {
    let Ok(Scalar::Map(object)) = to_scalar(value) else {
        return BTreeMap::new();
    };
    let (mut fields, extra): (BTreeMap<String, Scalar>, BTreeMap<String, Scalar>) =
        object.into_iter().partition(|(k, _)| known.contains(k));
    if !extra.is_empty() {
        fields.insert(EXTRA.into(), Scalar::Map(extra));
    }
    fields
}

/// The times of `task`'s events ([`schema::TASK_EVENTS`]), by name, in milliseconds since the Unix epoch: those it
/// records a time for; none when it records none.
fn event_times(task: &Task) -> Option<Scalar> {
    let times: BTreeMap<String, Scalar> = [
        ("created", task.created_at()),
        ("started", task.started_at()),
        ("done", task.completed_at()),
        ("skipped", task.skipped_at()),
    ]
    .into_iter()
    .filter_map(|(event, at)| Some((event.to_owned(), Scalar::Int(at?.unix_millis()))))
    .collect();
    (!times.is_empty()).then_some(Scalar::Map(times))
}

/// A text as sidedb keeps it.
fn text(text: impl Into<String>) -> Scalar {
    Scalar::String(text.into())
}

/// A record with its vocabulary: what the store's own fields of a task and a status are worked out from.
#[derive(Debug, Clone, Copy)]
pub struct RecordContext<'a> {
    pub record: &'a ProjectRecord,
    pub vocabulary: &'a Vocabulary,
}

impl RecordContext<'_> {
    /// What the store writes of `task` beyond its own fields: its status with its kind ([`TASK_STATUS`], in place of
    /// the status alone), its key, its collection, its open issues and its events' times.
    fn task_store_fields(&self, task: &Task) -> [(&'static str, Option<Scalar>); 5] {
        let open = task.threads().iter().filter(|thread| thread.open).count();
        [
            (
                TASK_STATUS,
                task.status().map(|id| {
                    let mut status = BTreeMap::from([("id".to_owned(), text(id.as_str()))]);
                    if let Some(kind) = task.kind(self.vocabulary) {
                        status.insert("kind".to_owned(), text(kind.as_str()));
                    }
                    Scalar::Map(status)
                }),
            ),
            (
                KEY,
                atm_common::keys::key_of(self.record, task).map(|key| text(key.to_string())),
            ),
            (COLLECTION, Some(self.collection())),
            (
                OPEN_ISSUES,
                Some(Scalar::Int(i64::try_from(open).unwrap_or(i64::MAX))),
            ),
            (EVENT_TIMES, event_times(task)),
        ]
    }

    fn collection(&self) -> Scalar {
        text(self.record.collection().name())
    }
}

/// An item a record holds, borrowed from it: what the store should hold for it.
#[derive(Debug, Clone)]
enum RecordItem<'a> {
    Project(Box<ProjectInfo>),
    Status(i64, &'a TermEntry),
    Sprint(i64, &'a Sprint),
    Release(i64, &'a Release),
    Task(&'a Task),
}

impl RecordItem<'_> {
    /// Whether the stored item holds the same value, so its fields needn't be compared.
    fn same_as(&self, stored: &ProjectItem) -> bool {
        match (self, stored) {
            (Self::Project(info), ProjectItem::Project(held)) => info == held,
            (Self::Status(place, entry), ProjectItem::Status(held)) => {
                *place == held.place && *entry == &held.entry
            }
            (Self::Sprint(place, entry), ProjectItem::Sprint(held)) => {
                *place == held.place && *entry == &held.entry
            }
            (Self::Release(place, entry), ProjectItem::Release(held)) => {
                *place == held.place && *entry == &held.entry
            }
            (Self::Task(task), ProjectItem::Task(held)) => *task == &held.task,
            _ => false,
        }
    }

    /// Its fields, in `context`.
    fn fields(&self, context: RecordContext) -> BTreeMap<String, Scalar> {
        match self {
            Self::Project(info) => fields_of(info.as_ref(), &PROJECT_FIELDS),
            Self::Status(place, entry) => {
                let mut fields = fields_of(entry, &STATUS_FIELDS);
                fields.insert(PLACE.into(), Scalar::Int(*place));
                fields.insert(COLLECTION.into(), context.collection());
                fields
            }
            Self::Sprint(place, entry) => placed_fields(entry, &SPRINT_FIELDS, *place),
            Self::Release(place, entry) => placed_fields(entry, &RELEASE_FIELDS, *place),
            Self::Task(task) => {
                let mut fields = fields_of(task, &TASK_FIELDS);
                for (field, value) in context.task_store_fields(task) {
                    if let Some(value) = value {
                        fields.insert(field.into(), value);
                    }
                }
                fields
            }
        }
    }

    /// The items it links to, by their names: a task's dependencies of this project, its sprint, and the tasks of this
    /// project it was made from (an inbox item before ADR-019, `IN-<n>`, names no item).
    fn links(&self) -> Vec<(&'static str, ItemName)> {
        let Self::Task(task) = self else {
            return Vec::new();
        };
        let mut links: Vec<(&'static str, ItemName)> = task
            .dependencies()
            .filter_map(|dep| match dep {
                TaskReference::Task(dep) => Some((DEPENDS_ON, ItemName::of(TASK, dep.to_string()))),
                TaskReference::Foreign(_) => None,
            })
            .collect();
        if let Some(sprint) = task.sprint() {
            links.push((IN, ItemName::of(SPRINT, sprint.to_string())));
        }
        links.extend(task.sources().filter_map(|source| match source {
            Source::Task(TaskReference::Task(from)) => {
                Some((FROM, ItemName::of(TASK, from.to_string())))
            }
            _ => None,
        }));
        links
    }
}

fn placed_fields<T: Serialize>(
    entry: &T,
    known: &[String],
    place: i64,
) -> BTreeMap<String, Scalar> {
    let mut fields = fields_of(entry, known);
    fields.insert(PLACE.into(), Scalar::Int(place));
    fields
}

/// What the stored item's value encodes as, in the context it was written in: what its fields are now.
fn stored_fields(item: &ProjectItem, context: RecordContext) -> BTreeMap<String, Scalar> {
    match item {
        ProjectItem::Project(info) => fields_of(info.as_ref(), &PROJECT_FIELDS),
        ProjectItem::Status(held) => RecordItem::Status(held.place, &held.entry).fields(context),
        ProjectItem::Sprint(held) => RecordItem::Sprint(held.place, &held.entry).fields(context),
        ProjectItem::Release(held) => RecordItem::Release(held.place, &held.entry).fields(context),
        ProjectItem::Task(held) => RecordItem::Task(&held.task).fields(context),
    }
}

/// The items a record is kept as, in its order: the project's settings, its statuses, sprints and releases, its tasks.
///
/// # Errors
/// An entry of the settings' lists that isn't one, a task without an ID, two tasks with one ID: the store keeps each by
/// its ID.
fn record_items(record: &ProjectRecord) -> Result<Vec<(ItemName, RecordItem<'_>)>> {
    let info = record.info();
    let mut items = vec![(
        ItemName::of(PROJECT, ""),
        RecordItem::Project(Box::new(info.without_listed())),
    )];
    let no_id = |list: &str| {
        Error::Invalid(format!(
            "the meta's {list} holds an entry without an id, which the sidedb store can't keep"
        ))
    };
    for (place, entry) in (0..).zip(info.status_entries()) {
        let (entry, id) = entry
            .and_then(|e| Some((e, e.id()?)))
            .ok_or_else(|| no_id("statuses"))?;
        items.push((ItemName::of(STATUS, id), RecordItem::Status(place, entry)));
    }
    for (place, entry) in (0..).zip(info.sprint_entries()) {
        let entry = entry.ok_or_else(|| no_id("sprints"))?;
        items.push((
            ItemName::of(SPRINT, entry.id().as_str()),
            RecordItem::Sprint(place, entry),
        ));
    }
    for (place, entry) in (0..).zip(info.release_entries()) {
        let entry = entry.ok_or_else(|| no_id("releases"))?;
        items.push((
            ItemName::of(RELEASE, entry.id().as_str()),
            RecordItem::Release(place, entry),
        ));
    }
    let mut seen = HashSet::new();
    for task in record.tasks() {
        let id = task.id().ok_or_else(|| {
            Error::Invalid("a task without an id, which the sidedb store can't keep".into())
        })?;
        if !seen.insert(id) {
            return Err(Error::Invalid(format!(
                "two tasks with the id {id}, which the sidedb store keeps once"
            )));
        }
        items.push((ItemName::of(TASK, id.as_str()), RecordItem::Task(task)));
    }
    Ok(items)
}

/// An ID as its text: how sidedb's import names an item or a link.
fn as_text<T: std::fmt::Display, S: Serializer>(
    id: &T,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_str(id)
}

/// The item a line of an import changes: one it creates, of a kind, or one it updates.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineTarget {
    Create(&'static str),
    Update(#[serde(serialize_with = "as_text")] ItemId),
}

/// One change to an item's fields or links, as sidedb's import reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ItemOp {
    Set {
        field: String,
        value: Scalar,
    },
    /// A text field, merged character by character.
    SetText {
        field: String,
        text: String,
    },
    Unset {
        field: String,
    },
    Link {
        rel: &'static str,
        #[serde(serialize_with = "as_text")]
        target: ItemId,
    },
    Unlink {
        #[serde(serialize_with = "as_text")]
        link: LinkId,
    },
    Delete,
}

/// One line of an import: the changes to one item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportLine {
    #[serde(flatten)]
    pub target: LineTarget,
    pub ops: Vec<ItemOp>,
}

/// The item writes that make the items hold a record: the lines of one import, and the links to items those lines
/// create, written once the import has given them their IDs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WritePlan {
    /// One change a line, as `Items::import` reads them.
    pub lines: Vec<ImportLine>,
    /// The items the lines create, by their line.
    pub created: Vec<(usize, ItemName)>,
    /// Links from an item to one the import creates: the item, the relation and the target.
    pub later_links: Vec<(ItemName, &'static str, ItemName)>,
}

impl WritePlan {
    /// Whether it writes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.later_links.is_empty()
    }
}

/// The op that sets `field` to `value`: text as an edit of the text, anything else set whole.
fn set_op(field: &str, value: &Scalar) -> ItemOp {
    match value {
        Scalar::String(text) if schema::is_text(field) => ItemOp::SetText {
            field: field.to_owned(),
            text: text.clone(),
        },
        _ => ItemOp::Set {
            field: field.to_owned(),
            value: value.clone(),
        },
    }
}

/// The ops that make fields `before` into `after`: those that differ set, those gone unset.
fn field_ops(before: &BTreeMap<String, Scalar>, after: &BTreeMap<String, Scalar>) -> Vec<ItemOp> {
    let mut ops: Vec<ItemOp> = after
        .iter()
        .filter(|(field, value)| before.get(*field) != Some(value))
        .map(|(field, value)| set_op(field, value))
        .collect();
    ops.extend(
        before
            .keys()
            .filter(|field| !after.contains_key(*field))
            .map(|field| ItemOp::Unset {
                field: field.clone(),
            }),
    );
    ops
}

/// The items a store holds, each as what it is, and those it can't read, which the next write deletes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectItems {
    items: BTreeMap<ItemId, ProjectItem>,
    unreadable: BTreeSet<ItemId>,
}

impl ProjectItems {
    /// Item `id` holds `item` now; none for one atm can't read ([`decode`]).
    pub fn put(&mut self, id: ItemId, item: Option<ProjectItem>) {
        if let Some(item) = item {
            self.unreadable.remove(&id);
            self.items.insert(id, item);
        } else {
            self.items.remove(&id);
            self.unreadable.insert(id);
        }
    }

    /// Item `id` is gone.
    pub fn remove(&mut self, id: &ItemId) {
        self.items.remove(id);
        self.unreadable.remove(id);
    }

    /// Every item is gone.
    pub fn clear(&mut self) {
        self.items.clear();
        self.unreadable.clear();
    }

    /// The task item `id` holds, if it holds one.
    #[must_use]
    pub fn task(&self, id: &ItemId) -> Option<&Task> {
        match self.items.get(id)? {
            ProjectItem::Task(item) => Some(&item.task),
            _ => None,
        }
    }

    /// The project's settings item, if it holds one.
    #[must_use]
    pub fn settings(&self) -> Option<&ProjectInfo> {
        self.items.values().find_map(|item| match item {
            ProjectItem::Project(info) => Some(info.as_ref()),
            _ => None,
        })
    }

    /// Every item atm can read, by its name.
    #[must_use]
    pub fn names(&self) -> HashMap<ItemName, ItemId> {
        self.items
            .iter()
            .filter_map(|(id, item)| item.name().map(|name| (name, *id)))
            .collect()
    }

    /// The record the items hold: the project item's settings with its statuses, sprints and releases in their places,
    /// and the tasks in the order they were created.
    #[must_use]
    pub fn record(&self) -> ProjectRecord {
        let mut info = None;
        let mut statuses: Vec<(i64, TermEntry)> = Vec::new();
        let mut sprints: Vec<(i64, Sprint)> = Vec::new();
        let mut releases: Vec<(i64, Release)> = Vec::new();
        let mut tasks = Vec::new();
        // In the items' order, so entries in one place keep it, and tasks are in the order they were created
        for item in self.items.values() {
            match item {
                ProjectItem::Project(settings) => info = Some(settings.as_ref().clone()),
                ProjectItem::Status(s) => statuses.push((s.place, s.entry.clone())),
                ProjectItem::Sprint(s) => sprints.push((s.place, s.entry.clone())),
                ProjectItem::Release(r) => releases.push((r.place, r.entry.clone())),
                ProjectItem::Task(item) => tasks.push(item.task.clone()),
            }
        }
        statuses.sort_by_key(|(place, _)| *place);
        sprints.sort_by_key(|(place, _)| *place);
        releases.sort_by_key(|(place, _)| *place);
        let mut record = ProjectRecord::of(info.unwrap_or_default(), tasks);
        if !statuses.is_empty() {
            record.set_terms(
                VocabList::Status,
                statuses.into_iter().map(|(_, e)| e).collect(),
            );
        }
        if !sprints.is_empty() {
            let sprints: Vec<Sprint> = sprints.into_iter().map(|(_, s)| s).collect();
            record.set_sprints(&sprints);
        }
        if !releases.is_empty() {
            let releases: Vec<Release> = releases.into_iter().map(|(_, r)| r).collect();
            record.set_releases(&releases);
        }
        record
    }

    /// The item writes that make the items, written in the context `stored`, hold the record of `after`. An item whose
    /// value is the same is left as it is, but for its links; one whose value changed gets the fields it lacks set and
    /// those it shouldn't hold unset; one the record has and the store doesn't is created; one the store holds and the
    /// record doesn't, or one atm can't read, is deleted. A link may reach an item of another collection (`others`,
    /// by name), which is never written.
    ///
    /// # Errors
    /// As [`record_items`]: what the store can't key.
    pub fn plan<S: std::hash::BuildHasher>(
        &self,
        stored: RecordContext,
        after: RecordContext,
        others: &HashMap<ItemName, ItemId, S>,
    ) -> Result<WritePlan> {
        let by_name = self.names();
        let target_of = |name: &ItemName| by_name.get(name).or_else(|| others.get(name)).copied();
        let wanted = record_items(after.record)?;
        let wanted_names: BTreeSet<&ItemName> = wanted.iter().map(|(name, _)| name).collect();
        let mut plan = WritePlan::default();
        for (name, item) in &wanted {
            let existing = by_name
                .get(name)
                .and_then(|id| Some((*id, self.items.get(id)?)));
            let mut ops = match existing {
                Some((_, held)) if item.same_as(held) && same_store_fields(held, stored, after) => {
                    Vec::new()
                }
                Some((_, held)) => field_ops(&stored_fields(held, stored), &item.fields(after)),
                None => field_ops(&BTreeMap::new(), &item.fields(after)),
            };
            // The links: those to stored items now, those to items this write creates once it has
            let held_links = match existing {
                Some((_, ProjectItem::Task(held))) => held.links.as_slice(),
                _ => &[],
            };
            let mut targets = BTreeSet::new();
            for (rel, target) in item.links() {
                match target_of(&target) {
                    Some(target_id) => {
                        targets.insert((rel, target_id));
                        if !held_links
                            .iter()
                            .any(|l| l.rel == rel && l.target == target_id)
                        {
                            ops.push(ItemOp::Link {
                                rel,
                                target: target_id,
                            });
                        }
                    }
                    None if wanted_names.contains(&target) => {
                        plan.later_links.push((name.clone(), rel, target));
                    }
                    // A dependency the project doesn't have (deleted, or never there): no link
                    None => {}
                }
            }
            for link in held_links {
                if !targets.contains(&(link.rel.as_str(), link.target)) {
                    ops.push(ItemOp::Unlink { link: link.id });
                }
            }
            match existing {
                Some((id, _)) if !ops.is_empty() => {
                    plan.lines.push(ImportLine {
                        target: LineTarget::Update(id),
                        ops,
                    });
                }
                Some(_) => {}
                None => {
                    plan.created.push((plan.lines.len(), name.clone()));
                    plan.lines.push(ImportLine {
                        target: LineTarget::Create(name.kind),
                        ops,
                    });
                }
            }
        }
        let gone = self
            .items
            .iter()
            .filter(|(_, item)| item.name().is_none_or(|n| !wanted_names.contains(&n)))
            .map(|(id, _)| id)
            .chain(&self.unreadable);
        for id in gone {
            plan.lines.push(ImportLine {
                target: LineTarget::Update(*id),
                ops: vec![ItemOp::Delete],
            });
        }
        Ok(plan)
    }
}

/// Whether the store's own fields of `held` come out the same in both contexts: a task's status kind, key and
/// collection, a status's collection (they change with the vocabulary, the key and the collection, not the item).
fn same_store_fields(held: &ProjectItem, stored: RecordContext, after: RecordContext) -> bool {
    match held {
        ProjectItem::Task(item) => {
            stored.task_store_fields(&item.task) == after.task_store_fields(&item.task)
        }
        ProjectItem::Status(_) => stored.collection() == after.collection(),
        _ => true,
    }
}

/// The lines that write a plan's later links, once the import has given the items it created their IDs (`ids`, by
/// name, with every item stored before it).
#[must_use]
pub fn link_lines<S: std::hash::BuildHasher>(
    later: &[(ItemName, &'static str, ItemName)],
    ids: &HashMap<ItemName, ItemId, S>,
) -> Vec<ImportLine> {
    let mut by_item: Vec<(ItemId, Vec<ItemOp>)> = Vec::new();
    for (from, rel, to) in later {
        let (Some(from), Some(to)) = (ids.get(from), ids.get(to)) else {
            continue;
        };
        let op = ItemOp::Link { rel, target: *to };
        match by_item.iter_mut().find(|(id, _)| id == from) {
            Some((_, ops)) => ops.push(op),
            None => by_item.push((*from, vec![op])),
        }
    }
    by_item
        .into_iter()
        .map(|(id, ops)| ImportLine {
            target: LineTarget::Update(id),
            ops,
        })
        .collect()
}

#[cfg(test)]
mod tests;
