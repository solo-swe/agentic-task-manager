use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use atm_common::project::TermEntry;
use atm_common::project_record::VocabList;
use atm_common::{
    Collection, Error, Project, ProjectRecord, RecordVersion, Release, Result, Source, Sprint,
    Task, TaskReference, Vocabulary,
};
use atm_fs::sidedb::lines::{self, ImportLine, ItemOp, LineTarget};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sidedb::{ItemId, ItemVersion, LinkId, Scalar};

use super::schema::{
    self, COLLECTION, DEPENDS_ON, EVENT_TIMES, EXTRA, FROM, IN, KEY, OPEN_ISSUES, PLACE, PROJECT,
    RANK, RELEASE, SPRINT, STATUS, TASK, TASK_STATUS,
};
use super::stamp;
use atm_fs::sidedb::scalar::{field_scalar, from_fields, from_scalar, to_scalar};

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
pub struct ListEntry<T> {
    pub place: i64,
    pub entry: T,
}

/// A task, with its links as they are stored (their IDs, to take one away).
#[derive(Debug, Clone, PartialEq)]
pub struct TaskItem {
    pub task: Task,
    pub links: Vec<StoredLink>,
    /// The rank the store wrote beside it ([`schema::RANK`]): none until its first write since the page lens (ATM-1251),
    /// which writes it.
    pub rank: Option<i64>,
}

/// An item the store holds, as what it is.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectItem {
    /// The project's settings, but its statuses, sprints and releases.
    Project(Box<Project>),
    Status(ListEntry<TermEntry>),
    Sprint(ListEntry<Sprint>),
    Release(ListEntry<Release>),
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

/// A record's value, as a change starts from it.
#[derive(Debug, Clone, Copy)]
pub enum RecordValue<'a> {
    Task(&'a Task),
    Project(&'a Project),
    Sprint(&'a Sprint),
    Release(&'a Release),
}

/// What a writer's change starts from: the record's value, and the version its writer's copy arrived with from the
/// store's read.
#[derive(Debug, Clone, Copy)]
pub struct ReaderRecord<'a> {
    pub value: RecordValue<'a>,
    pub version: Option<&'a RecordVersion>,
}

impl RecordValue<'_> {
    fn name(&self) -> Option<ItemName> {
        match self {
            Self::Task(task) => task.id().map(|id| ItemName::of(TASK, id.as_str())),
            Self::Project(_) => Some(ItemName::of(PROJECT, "")),
            Self::Sprint(sprint) => Some(ItemName::of(SPRINT, sprint.id().as_str())),
            Self::Release(release) => Some(ItemName::of(RELEASE, release.id().as_str())),
        }
    }
}

impl ProjectItem {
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

fn typed<T: DeserializeOwned>(
    fields: &BTreeMap<String, Scalar>,
    known: &[String],
    read_at: Option<&Scalar>,
) -> Option<T> {
    typed_with(fields, &BTreeMap::new(), known, read_at)
}

fn typed_with<T: DeserializeOwned>(
    fields: &BTreeMap<String, Scalar>,
    in_place: &BTreeMap<String, Scalar>,
    known: &[String],
    read_at: Option<&Scalar>,
) -> Option<T> {
    let mut object: Vec<(&str, &Scalar)> = known
        .iter()
        .filter_map(|field| {
            let value = in_place
                .get(field)
                .or_else(|| field_value(fields, field))?;
            Some((field.as_str(), value))
        })
        .chain(read_at.map(|version| (RecordVersion::READ_FIELD, version)))
        .collect();
    if let Some(Scalar::Map(extra)) = fields.get(EXTRA) {
        for (name, value) in extra {
            if name != RecordVersion::READ_FIELD && !object.iter().any(|(held, _)| held == name) {
                object.push((name, value));
            }
        }
    }
    from_fields(object).ok()
}

fn field_value<'a>(fields: &'a BTreeMap<String, Scalar>, field: &str) -> Option<&'a Scalar> {
    let value = fields.get(field)?;
    if field == TASK_STATUS
        && let Scalar::Map(status) = value
        && let Some(id) = status.get("id")
    {
        return Some(id);
    }
    Some(value)
}

/// An item of `kind`, from its fields and its links, as what it is, read at `version` (none: an item not read from
/// the store). None for a kind atm doesn't know, or an entry or a task without an ID: the next write deletes it.
#[must_use]
pub fn decode(
    kind: &str,
    fields: &BTreeMap<String, Scalar>,
    links: Vec<StoredLink>,
    version: Option<&ItemVersion>,
) -> Option<ProjectItem> {
    let place = match fields.get(PLACE) {
        Some(Scalar::Int(place)) => *place,
        _ => 0,
    };
    let read_at = version.map(|v| Scalar::String(v.to_string()));
    let read_at = read_at.as_ref();
    let item = match kind {
        PROJECT => ProjectItem::Project(Box::new(typed(fields, &PROJECT_FIELDS, read_at)?)),
        STATUS => ProjectItem::Status(ListEntry {
            place,
            entry: typed(fields, &STATUS_FIELDS, None)?,
        }),
        SPRINT => ProjectItem::Sprint(ListEntry {
            place,
            entry: typed(fields, &SPRINT_FIELDS, read_at)?,
        }),
        RELEASE => ProjectItem::Release(ListEntry {
            place,
            entry: typed(fields, &RELEASE_FIELDS, read_at)?,
        }),
        TASK => ProjectItem::Task(Box::new(TaskItem {
            task: typed_with(
                fields,
                &stamp::read_in_place(fields),
                &TASK_FIELDS,
                read_at,
            )?,
            links,
            rank: match fields.get(RANK) {
                Some(Scalar::Int(rank)) => Some(*rank),
                _ => None,
            },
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
    let decoded = decode(kind, &fields, links, Some(item.version()));
    (collection_of(kind, &fields), decoded)
}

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
    fn rank(&self, task: &Task) -> i64 {
        i64::try_from(task.priority_rank(self.vocabulary)).unwrap_or(i64::MAX)
    }

    fn task_store_fields(&self, task: &Task) -> [(&'static str, Option<Scalar>); 6] {
        let open = task.threads().iter().filter(|thread| thread.open).count();
        [
            (RANK, Some(Scalar::Int(self.rank(task)))),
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
                atm_common::keys::key_of(self.record.info(), task).map(|key| text(key.to_string())),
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

#[derive(Debug, Clone)]
enum RecordItem<'a> {
    Project(Box<Project>),
    Status(i64, &'a TermEntry),
    Sprint(i64, &'a Sprint),
    Release(i64, &'a Release),
    Task(&'a Task),
}

impl RecordItem<'_> {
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
                stamp::put_stamps(task, &mut fields);
                fields
            }
        }
    }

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

fn stored_fields(item: &ProjectItem, context: RecordContext) -> BTreeMap<String, Scalar> {
    match item {
        ProjectItem::Project(info) => fields_of(info.as_ref(), &PROJECT_FIELDS),
        ProjectItem::Status(held) => RecordItem::Status(held.place, &held.entry).fields(context),
        ProjectItem::Sprint(held) => RecordItem::Sprint(held.place, &held.entry).fields(context),
        ProjectItem::Release(held) => RecordItem::Release(held.place, &held.entry).fields(context),
        ProjectItem::Task(held) => {
            let mut fields = RecordItem::Task(&held.task).fields(context);
            match held.rank {
                Some(rank) => fields.insert(RANK.into(), Scalar::Int(rank)),
                None => fields.remove(RANK),
            };
            fields
        }
    }
}

fn record_items(record: &ProjectRecord) -> Result<Vec<(ItemName, RecordItem<'_>)>> {
    let info = record.info();
    let mut items = vec![(
        ItemName::of(PROJECT, ""),
        RecordItem::Project(Box::new(info.without_statuses())),
    )];
    let no_id = |list: &str| {
        Error::Invalid(format!(
            "the meta's {list} holds an entry without an id, which the sidedb store can't keep"
        ))
    };
    for (place, entry) in (0..).zip(info.status_entries()) {
        let id = entry.id().ok_or_else(|| no_id("statuses"))?;
        items.push((ItemName::of(STATUS, id), RecordItem::Status(place, entry)));
    }
    for (place, entry) in (0..).zip(record.sprint_entries()) {
        items.push((
            ItemName::of(SPRINT, entry.id().as_str()),
            RecordItem::Sprint(place, entry),
        ));
    }
    for (place, entry) in (0..).zip(record.release_entries()) {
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

#[cfg(test)]
impl WritePlan {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.later_links.is_empty()
    }
}

fn field_ops(
    item: &RecordItem,
    before: &BTreeMap<String, Scalar>,
    after: &BTreeMap<String, Scalar>,
) -> Vec<ItemOp> {
    if matches!(item, RecordItem::Task(_)) {
        let mut ops = lines::field_ops(before, after, schema::is_text);
        ops.extend(stamp::list_ops(before, after));
        ops
    } else {
        lines::field_ops(before, after, |_| false)
    }
}

/// The items a store holds, each as what it is, and those it can't read, which the next write deletes, each with the
/// version it was read at, which a write names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectItems {
    items: BTreeMap<ItemId, ProjectItem>,
    unreadable: BTreeSet<ItemId>,
    versions: BTreeMap<ItemId, ItemVersion>,
}

impl ProjectItems {
    /// Item `id` holds `item` now, read at `version`; none for one atm can't read ([`decode`]).
    pub fn put(&mut self, id: ItemId, version: ItemVersion, item: Option<ProjectItem>) {
        self.versions.insert(id, version);
        if let Some(item) = item {
            self.unreadable.remove(&id);
            self.items.insert(id, item);
        } else {
            self.items.remove(&id);
            self.unreadable.insert(id);
        }
    }

    /// Each item holding one of `records` is taken as its writer read it: its value, at the version it was read at, so
    /// a write names that version and changes only what the writer changed. A record read at no version, or one no
    /// item holds, leaves the items as they are.
    ///
    /// # Errors
    /// `Conflict` for a version this store never gave.
    pub fn read_as<'a>(
        &mut self,
        records: impl IntoIterator<Item = ReaderRecord<'a>>,
    ) -> Result<()> {
        let names = self.names();
        for record in records {
            let (Some(version), Some(name)) = (record.version, record.value.name()) else {
                continue;
            };
            let Some(id) = names.get(&name).copied() else {
                continue;
            };
            let version: ItemVersion = version.as_str().parse().map_err(|_| {
                Error::Conflict(format!(
                    "{} was read at a version this store never gave: read it again",
                    name.id
                ))
            })?;
            match (self.items.get_mut(&id), record.value) {
                (Some(ProjectItem::Task(item)), RecordValue::Task(task)) => {
                    item.task = task.clone();
                }
                (Some(ProjectItem::Project(settings)), RecordValue::Project(project)) => {
                    **settings = project.without_statuses();
                }
                (Some(ProjectItem::Sprint(held)), RecordValue::Sprint(sprint)) => {
                    held.entry = sprint.clone();
                }
                (Some(ProjectItem::Release(held)), RecordValue::Release(release)) => {
                    held.entry = release.clone();
                }
                _ => continue,
            }
            self.versions.insert(id, version);
        }
        Ok(())
    }

    fn update_of(&self, id: ItemId) -> Result<LineTarget> {
        let version = self.versions.get(&id).ok_or_else(|| {
            Error::failed(format!(
                "the sidedb store: item {id} was read at no version"
            ))
        })?;
        Ok(LineTarget::Update(id, version.clone()))
    }

    #[cfg(test)]
    #[must_use]
    pub fn task(&self, id: &ItemId) -> Option<&Task> {
        match self.items.get(id)? {
            ProjectItem::Task(item) => Some(&item.task),
            _ => None,
        }
    }

    /// The project's settings item, if it holds one.
    #[must_use]
    pub fn settings(&self) -> Option<&Project> {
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
                Some((_, held)) => {
                    field_ops(item, &stored_fields(held, stored), &item.fields(after))
                }
                None => field_ops(item, &BTreeMap::new(), &item.fields(after)),
            };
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
                        target: self.update_of(id)?,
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
                target: self.update_of(*id)?,
                ops: vec![ItemOp::Delete],
            });
        }
        Ok(plan)
    }
}

fn same_store_fields(held: &ProjectItem, stored: RecordContext, after: RecordContext) -> bool {
    match held {
        ProjectItem::Task(item) => {
            item.rank == Some(after.rank(&item.task))
                && stored.task_store_fields(&item.task) == after.task_store_fields(&item.task)
        }
        ProjectItem::Status(_) => stored.collection() == after.collection(),
        _ => true,
    }
}

/// The items a plan's later links are written from, once the import has given the items it created their IDs (`ids`,
/// by name, with every item stored before it).
#[must_use]
pub fn link_sources<S: std::hash::BuildHasher>(
    later: &[(ItemName, &'static str, ItemName)],
    ids: &HashMap<ItemName, ItemId, S>,
) -> Vec<ItemId> {
    let mut sources: Vec<ItemId> = later
        .iter()
        .filter(|(_, _, to)| ids.contains_key(to))
        .filter_map(|(from, _, _)| ids.get(from).copied())
        .collect();
    sources.sort_unstable();
    sources.dedup();
    sources
}

/// The lines that write a plan's later links, once the import has given the items it created their IDs (`ids`, by
/// name, with every item stored before it), each from the version of its item `versions` holds; one whose item has
/// none isn't written.
#[must_use]
pub fn link_lines<S: std::hash::BuildHasher, V: std::hash::BuildHasher>(
    later: &[(ItemName, &'static str, ItemName)],
    ids: &HashMap<ItemName, ItemId, S>,
    versions: &HashMap<ItemId, ItemVersion, V>,
) -> Vec<ImportLine> {
    let mut by_item: Vec<(ItemId, Vec<ItemOp>)> = Vec::new();
    let mut place: HashMap<ItemId, usize> = HashMap::new();
    for (from, rel, to) in later {
        let (Some(from), Some(to)) = (ids.get(from), ids.get(to)) else {
            continue;
        };
        let op = ItemOp::Link { rel, target: *to };
        let at = *place.entry(*from).or_insert_with(|| {
            by_item.push((*from, Vec::new()));
            by_item.len() - 1
        });
        by_item[at].1.push(op);
    }
    by_item
        .into_iter()
        .filter_map(|(id, ops)| {
            Some(ImportLine {
                target: LineTarget::Update(id, versions.get(&id)?.clone()),
                ops,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
