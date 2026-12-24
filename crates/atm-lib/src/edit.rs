//! Adding tasks (`atm task add`, one task or many). IDs come from `meta.next_id`
//! inside the store's change, so two agents adding at once never get the same one (docs/v4/data-model.md DM-2.3).
//! Status and timestamps aren't given here: atm sets them.

use std::collections::{HashMap, HashSet};

use atm_common::collection::Feature;
use atm_common::components::{check_components, suggest_components};
use atm_common::ids::task_key;
use atm_common::keys::{key_of, keys_format, next_task_number, resolve};
use atm_common::quote::quoted;
use atm_common::{
    Actor, Collaborator, ComponentId, Error, FieldChange, Instant, Kind, Label, PriorityId,
    ProjectKey, ProjectPath, ProjectRecord, ReleaseId, Result, ReviewMode, Sprint, SprintId,
    SprintState, Task, TaskId, TaskReference, TypeId, Vocabulary,
};
use atm_db::working::ChangeData;

use crate::project::Project;

mod input_value;
mod new_task;

pub use new_task::{BatchReference, ComponentChoice, NewTask, collaborator, review_mode};

/// A project's ID pattern when it has no numbered task yet: `T-001`.
const DEFAULT_ID: (&str, usize) = ("T-", 3);

/// `(prefix, digits)` of an ID that ends in a number (`T-001`: `("T-", "001")`).
fn split_id(id: &str) -> Option<(&str, &str)> {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| id.split_at(id.len() - digits))
}

pub(crate) fn task_ids(record: &ProjectRecord) -> impl Iterator<Item = &TaskId> {
    record.tasks().iter().filter_map(Task::id)
}

/// The project's ID pattern: the prefix and digit count of its last numbered task ID (`T-001`: `("T-", 3)`).
fn id_format(record: &ProjectRecord) -> (String, usize) {
    let ids: Vec<&TaskId> = task_ids(record).collect();
    ids.iter()
        .rev()
        .find_map(|id| split_id(id.as_str()))
        .map_or((DEFAULT_ID.0.to_string(), DEFAULT_ID.1), |(p, d)| {
            (p.to_string(), d.len())
        })
}

/// `meta.next_id`, but never behind the highest ID in the file (tasks added by hand, or by an older atm).
/// The number is a whole number `meta.next_id` can hold: an ID's digits past that are no number of the pattern.
fn next_number(record: &ProjectRecord, prefix: &str) -> i64 {
    let floor = task_ids(record)
        .filter_map(|id| split_id(id.as_str()))
        .filter(|(p, _)| *p == prefix)
        .filter_map(|(_, d)| d.parse::<i64>().ok())
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    record.next_id().map_or(floor, |given| given.max(floor))
}

/// The number the next new task gets, in the project's pattern (`meta.next_id`, never behind the file's IDs).
pub(crate) fn next_free_number(record: &ProjectRecord) -> i64 {
    let (prefix, _) = id_format(record);
    next_number(record, &prefix)
}

/// `count` new IDs in the project's pattern; advances `meta.next_id`.
///
/// # Errors
/// A pattern whose IDs would be too long for an ID.
fn allocate_ids(record: &mut ProjectRecord, count: usize) -> Result<Vec<TaskId>> {
    let (prefix, width) = id_format(record);
    let first = next_number(record, &prefix);
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let ids = (0..count)
        .map(|n| TaskId::parse(&format!("{prefix}{:0width$}", first.saturating_add(n))))
        .collect::<Result<Vec<_>>>()?;
    record.set_next_id(first.saturating_add(count));
    Ok(ids)
}

/// What `atm label rename` says of a label no task has (one that can't be a label included).
#[must_use]
pub fn no_task_with_label(label: &str) -> Error {
    Error::Invalid(format!("no task has the label {}", quoted(label)))
}

/// What is said of a sprint `name` the project has no sprint of, with the open sprints there are.
fn no_sprint(vocab: &Vocabulary, name: &str) -> Error {
    let open: Vec<&str> = vocab
        .sprints
        .iter()
        .filter(|s| s.state() != SprintState::Closed)
        .map(|s| s.id().as_str())
        .collect();
    let known = if open.is_empty() {
        "none yet: atm sprint add".to_string()
    } else {
        open.join(", ")
    };
    Error::Invalid(format!(
        "no sprint {}; the open sprints: {known}",
        quoted(name)
    ))
}

/// The sprint an option names in `project`: a text no sprint can be called is no sprint of the project's, said with
/// the open sprints there are.
///
/// # Errors
/// A text no sprint can be called; task data that can't be read.
pub fn sprint_named(project: &Project, text: &str) -> Result<SprintId> {
    SprintId::parse(text).or_else(|_| Err(no_sprint(project.store().vocabulary()?, text)))
}

/// The stored ID of the sprint `name` (in any case), which a task can be put in: it must exist and not be closed
/// (SR-2.5).
pub(crate) fn open_sprint(vocab: &Vocabulary, name: &SprintId) -> Result<SprintId> {
    let closed = |s: &Sprint| s.state() == SprintState::Closed;
    let Some(sprint) = vocab.find_sprint(name) else {
        return Err(no_sprint(vocab, name.as_str()));
    };
    if closed(sprint) {
        return Err(Error::Invalid(format!(
            "the sprint {} is closed; a task can only go into a planned or active sprint",
            quoted(sprint.id().as_str())
        )));
    }
    Ok(sprint.id().clone())
}

/// `value`, one of the project's `known` IDs of `what` (`type`, `priority`).
fn check_known<'a, Id: PartialEq + AsRef<str> + 'a>(
    what: &str,
    value: &Id,
    known: impl Iterator<Item = &'a Id>,
) -> Result<()> {
    let known: Vec<&Id> = known.collect();
    if known.contains(&value) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "unknown {what} {}; use one of {}",
        quoted(value.as_ref()),
        known
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>()
            .join(", ")
    )))
}

/// A complete new task from what was given, checked against the vocabularies; its ID comes later. Its fields take
/// the order the task file has always had them in.
fn new_task(
    vocab: &Vocabulary,
    given: &NewTask,
    actor: Option<&Actor>,
    stamp: Instant,
) -> Result<Task> {
    // Tasks go into sprints (or the backlog): phases became sprints (SR-5.5, SR-8.3); a "phase" given is ignored
    let missing = |what: &str| Error::Invalid(format!("a new task needs a {what}"));
    // What its collection's policy allows (ADR-019): who adds, and the features a new task may name
    let collection = vocab.collection;
    let policy = collection.policy();
    collection.require_person(policy.add, actor, "add a task")?;
    if given.sprint.is_some() || given.release.is_some() {
        collection.require(Feature::Sprints)?;
    }
    if given.review.is_some() {
        collection.require(Feature::Reviews)?;
    }
    let typed = policy.has(Feature::TypesAndPriorities);
    if !typed && (given.task_type.is_some() || given.priority.is_some()) {
        collection.require(Feature::TypesAndPriorities)?;
    }
    let name = given
        .name
        .clone()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| missing("name"))?;
    let task_type = if typed {
        let task_type = given.task_type.clone().ok_or_else(|| missing("type"))?;
        check_known("type", &task_type, vocab.types.iter().map(|t| &t.id))?;
        Some(task_type)
    } else {
        None
    };
    if let Some(priority) = &given.priority {
        check_known("priority", priority, vocab.priorities.iter().map(|p| &p.id))?;
    }
    let mut task = Task::draft(&name);
    if let Some(task_type) = &task_type {
        task.set_type(task_type);
    }
    if let Some(priority) = &given.priority {
        task.set_priority(priority);
    }
    if !given.labels.is_empty() {
        task.set_labels(given.labels.clone());
    }
    task.set_description(given.description.as_deref().unwrap_or_default());
    task.set_requirements(given.requirements.clone());
    task.set_use_cases(given.use_cases.clone());
    task.set_status(&vocab.status_for(Kind::Todo, None)?);
    // Its dependencies name tasks of the file or placeholders of the batch: resolved once the new IDs are known
    // (add_tasks); here they take their place in the task's order
    task.set_dependencies(Vec::new());
    task.set_files(given.files.clone());
    task.mark_created(stamp, actor);
    if let Some(sprint) = &given.sprint {
        task.set_sprint(Some(&open_sprint(vocab, sprint)?), stamp);
    }
    if let Some(release) = &given.release {
        vocab.known_release(release)?;
        task.set_release(release);
    }
    // Auto (--components auto): the components its files are in (SR-2.7)
    let components: Vec<ComponentId> = match &given.components {
        ComponentChoice::Auto => suggest_components(vocab, &task.files()),
        ComponentChoice::Listed(ids) => {
            check_components(vocab, ids)?;
            ids.clone()
        }
    };
    if !components.is_empty() {
        task.set_components(components);
    }
    if let Some(review) = given.review {
        task.set_review_mode(review);
    }
    if let Some(with) = given.with {
        task.set_with(with);
    }
    if !given.related.is_empty() {
        // Resolved and checked once the new IDs are known (add_tasks); here it takes its place in the task's order
        task.set_related(Vec::new());
    }
    Ok(task)
}

/// A dependency cycle among `tasks` (as a list of IDs), if there is one. Depth-first with an explicit stack, not
/// recursion: a chain of thousands of tasks (or a hostile file) can't overflow it (docs/security-review.md F12).
/// Another project's task is never part of one: its dependencies are its project's.
pub(crate) fn find_cycle<'t>(tasks: &[&'t Task]) -> Option<Vec<&'t TaskId>> {
    let mut order: Vec<&TaskId> = Vec::new();
    let mut deps: HashMap<&TaskId, Vec<&TaskId>> = HashMap::new();
    for t in tasks {
        let Some(id) = t.id() else {
            continue;
        };
        let list: Vec<&TaskId> = t.dependencies().filter_map(TaskReference::task).collect();
        if deps.insert(id, list).is_none() {
            order.push(id);
        }
    }
    let mut done: HashSet<&TaskId> = HashSet::new();
    for start in &order {
        if done.contains(start) {
            continue;
        }
        // `path` is the current chain, `on_path` its positions, `stack` where each one's dependencies are at
        let mut path: Vec<&TaskId> = vec![start];
        let mut on_path: HashMap<&TaskId, usize> = HashMap::from([(*start, 0)]);
        let mut stack: Vec<(&TaskId, usize)> = vec![(start, 0)];
        while let Some((node, next)) = stack.last_mut() {
            let Some(dep) = deps[*node].get(*next).copied() else {
                if let Some(node) = path.pop() {
                    on_path.remove(node);
                    done.insert(node);
                }
                stack.pop();
                continue;
            };
            *next += 1;
            if let Some(&at) = on_path.get(dep) {
                let mut cycle: Vec<&TaskId> = path[at..].to_vec();
                cycle.push(dep);
                return Some(cycle);
            }
            if let Some((dep, _)) = deps.get_key_value(dep)
                && !done.contains(dep)
            {
                on_path.insert(dep, path.len());
                path.push(dep);
                stack.push((dep, 0));
            }
        }
    }
    None
}

/// A cycle's IDs, as messages show it (`T-1 -> T-2 -> T-1`).
fn shown_cycle(cycle: &[&TaskId]) -> String {
    cycle
        .iter()
        .map(|id| id.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}

/// The archived tasks' IDs, read from the change's own archive the first time something asks.
#[derive(Default)]
struct ArchiveIndex(Option<HashSet<TaskId>>);

impl ArchiveIndex {
    fn has(&mut self, work: &mut ChangeData, id: &TaskId) -> Result<bool> {
        if self.0.is_none() {
            let ids = task_ids(work.archive()?).cloned().collect();
            self.0 = Some(ids);
        }
        Ok(self.0.as_ref().is_some_and(|ids| ids.contains(id)))
    }
}

fn join(references: &[BatchReference]) -> String {
    references
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Which entry of the batch `reference` names by its placeholder, if one does.
fn placeholder_of(entries: &[NewTask], reference: &BatchReference) -> Option<usize> {
    entries
        .iter()
        .position(|e| e.placeholder.as_ref() == Some(reference))
}

/// Add `entries` (an entry's placeholder is what the others' dependencies and related tasks may name it by) to the
/// change's record at `stamp`, all or none. Returns the new tasks.
fn add_tasks(
    work: &mut ChangeData,
    entries: &[NewTask],
    actor: Option<&Actor>,
    stamp: Instant,
) -> Result<Vec<Task>> {
    let vocab = Vocabulary::of_record(&work.record)?;
    let mut tasks = entries
        .iter()
        .map(|e| new_task(&vocab, e, actor, stamp))
        .collect::<Result<Vec<Task>>>()?;
    for (n, entry) in entries.iter().enumerate() {
        if let Some(p) = &entry.placeholder
            && placeholder_of(entries, p) != Some(n)
        {
            let shown = match p {
                BatchReference::Text(text) => quoted(text),
                BatchReference::Other(shown) => shown.clone(),
            };
            return Err(Error::Invalid(format!(
                "placeholder ID {shown} is used twice"
            )));
        }
    }
    if keys_format(&work.record) {
        return add_keyed_tasks(work, tasks, entries);
    }
    let ids = allocate_ids(&mut work.record, tasks.len())?;
    // A placeholder named: the ID its entry gets; else the task named, as given (none for a value that isn't text,
    // or a text no task's ID can be)
    let rename = |reference: &BatchReference| -> Option<TaskId> {
        match placeholder_of(entries, reference) {
            Some(i) => Some(ids[i].clone()),
            None => TaskId::parse(reference.as_text()?).ok(),
        }
    };
    let existing: HashSet<TaskId> = task_ids(&work.record).cloned().collect();
    let known = |id: &TaskId| existing.contains(id) || ids.contains(id);
    let mut archived = ArchiveIndex::default();
    for ((task, real), entry) in tasks.iter_mut().zip(&ids).zip(entries) {
        task.set_id(real);
        let mut missing = Vec::new();
        let mut found = Vec::new();
        for d in &entry.dependencies {
            // An archived task is done: depending on it is fine, as atm doctor says (T-356)
            match rename(d) {
                Some(id) if known(&id) || archived.has(work, &id)? => {
                    found.push(TaskReference::Task(id));
                }
                Some(id) => missing.push(BatchReference::Text(id.to_string())),
                None => missing.push(d.clone()),
            }
        }
        if !missing.is_empty() {
            return Err(Error::Invalid(format!(
                "{real} ({}) depends on {}, which doesn't exist",
                task.name().unwrap_or_default(),
                join(&missing)
            )));
        }
        task.set_dependencies(found);
        if !entry.related.is_empty() {
            let mut kept = Vec::new();
            for other in &entry.related {
                let id = rename(other);
                if id.as_ref() == Some(real) {
                    return Err(Error::Invalid(format!("{real} can't be related to itself")));
                }
                match id {
                    Some(id) if known(&id) || archived.has(work, &id)? => {
                        kept.push(TaskReference::Task(id));
                    }
                    _ => {
                        return Err(Error::Invalid(format!(
                            "{real} can't be related to {other}, which doesn't exist"
                        )));
                    }
                }
            }
            task.set_related(kept);
        }
    }
    let all: Vec<&Task> = work.record.tasks().iter().chain(tasks.iter()).collect();
    if let Some(cycle) = find_cycle(&all) {
        return Err(Error::Invalid(format!(
            "these dependencies would make a cycle: {}",
            shown_cycle(&cycle)
        )));
    }
    work.tasks().extend(tasks.iter().cloned());
    Ok(tasks)
}

/// [`add_tasks`] in a keys-format file (ADR-007 §1): each new task gets a UUID and the next number, its key plain from
/// the start (ADR-009), and `meta.next_number` moves on. A dependency or related task is a placeholder of this batch,
/// or a reference [`resolve`] finds (a key, an earlier prefix, an alias, a UUID; archived ones too), stored as its UUID.
fn add_keyed_tasks(
    work: &mut ChangeData,
    mut tasks: Vec<Task>,
    entries: &[NewTask],
) -> Result<Vec<Task>> {
    let archive: Vec<Task> = work.archive()?.tasks().to_vec();
    let first = next_task_number(&work.record, &archive)?;
    // The last of the new numbers fits too (ATM-666): never one wrapped round to a number given already
    first
        .checked_add(tasks.len() as u64)
        .ok_or_else(|| Error::Invalid("no task numbers are left for these tasks".into()))?;
    let uuids: Vec<TaskId> = tasks.iter().map(|_| TaskId::new_uuid()).collect();
    let prefix = work
        .record
        .key()
        .map(ProjectKey::as_str)
        .unwrap_or_default()
        .to_string();
    let label = |n: usize| task_key(&prefix, first + n as u64);
    // A placeholder's UUID, or the UUID of the task a reference names; None when it names none
    let target = |reference: &BatchReference| -> Option<TaskId> {
        if let Some(i) = placeholder_of(entries, reference) {
            return Some(uuids[i].clone());
        }
        let found = resolve(&work.record, &archive, reference.as_text()?).ok()?;
        found.task.id().cloned()
    };
    for ((n, task), entry) in tasks.iter_mut().enumerate().zip(entries) {
        task.set_id(&uuids[n]);
        task.set_number(first + n as u64);
        let mut deps = Vec::new();
        let mut missing = Vec::new();
        for d in &entry.dependencies {
            match target(d) {
                Some(uuid) => deps.push(TaskReference::Task(uuid)),
                None => missing.push(d.clone()),
            }
        }
        if !missing.is_empty() {
            return Err(Error::Invalid(format!(
                "{} ({}) depends on {}, which doesn't exist",
                label(n),
                task.name().unwrap_or_default(),
                join(&missing)
            )));
        }
        task.set_dependencies(deps);
        if !entry.related.is_empty() {
            let mut kept = Vec::new();
            for other in &entry.related {
                let Some(uuid) = target(other) else {
                    return Err(Error::Invalid(format!(
                        "{} can't be related to {other}, which doesn't exist",
                        label(n)
                    )));
                };
                if uuid == uuids[n] {
                    return Err(Error::Invalid(format!(
                        "{} can't be related to itself",
                        label(n)
                    )));
                }
                kept.push(TaskReference::Task(uuid));
            }
            task.set_related(kept);
        }
    }
    let all: Vec<&Task> = work.record.tasks().iter().chain(tasks.iter()).collect();
    if let Some(cycle) = find_cycle(&all) {
        let shown = |id: &TaskId| {
            all.iter()
                .find(|t| t.id() == Some(id))
                .and_then(|t| key_of(&work.record, t))
                .map_or_else(|| id.to_string(), |key| key.to_string())
        };
        return Err(Error::Invalid(format!(
            "these dependencies would make a cycle: {}",
            cycle
                .iter()
                .map(|id| shown(id))
                .collect::<Vec<_>>()
                .join(" -> ")
        )));
    }
    work.record.set_next_number(first + tasks.len() as u64);
    work.tasks().extend(tasks.iter().cloned());
    Ok(tasks)
}

/// What `atm task add` added: the new tasks, and the vocabularies (for the components their files suggest).
#[derive(Debug, Clone)]
pub struct NewTasks {
    /// The new tasks, with their IDs.
    pub tasks: Vec<Task>,
    /// The project's vocabularies.
    pub vocab: Vocabulary,
}

/// `atm task add`: the tasks `entries` describe (an entry's placeholder is what the others' dependencies and related
/// tasks may name it by), with the next IDs, all or none, as the project's actor.
///
/// # Errors
/// The first entry that can't be added (no name or type, an unknown type, priority, sprint, release or component, a
/// dependency that doesn't exist, a cycle): nothing is written then.
pub fn add_new_tasks(project: &mut Project, entries: &[NewTask]) -> Result<NewTasks> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let tasks = add_tasks(work, entries, actor.as_ref(), stamp)?;
        let vocab = Vocabulary::of_record(&work.record)?;
        Ok(NewTasks { tasks, vocab })
    })
}

/// What `atm task edit` changes: what isn't given (`None`, or an empty list) changes nothing; `backlog` takes the task
/// out of its sprint; `components_auto` adds the components its files are in. An entry to remove that the task can't
/// hold (a label that isn't one) is simply not there to remove.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags
pub struct TaskEdit {
    /// A new name.
    pub name: Option<String>,
    /// A new description.
    pub description: Option<String>,
    /// The sprint to move it to (its ID in any case), or out of its sprint, into the backlog.
    pub sprint: FieldChange<SprintId>,
    /// A new type.
    pub type_: Option<TypeId>,
    /// A new priority.
    pub priority: Option<PriorityId>,
    /// A new release, or none.
    pub release: FieldChange<ReleaseId>,
    /// A new review mode, or none.
    pub review: FieldChange<ReviewMode>,
    /// Who it is done together with, or no one.
    pub with_: FieldChange<Collaborator>,
    /// Add the components its files are in.
    pub components_auto: bool,
    /// Files to add.
    pub add_files: Vec<ProjectPath>,
    /// Files to remove.
    pub remove_files: Vec<ProjectPath>,
    /// Dependencies to add.
    pub add_dependencies: Vec<TaskReference>,
    /// Dependencies to remove.
    pub remove_dependencies: Vec<TaskReference>,
    /// Labels to add.
    pub add_labels: Vec<Label>,
    /// Labels to remove.
    pub remove_labels: Vec<Label>,
    /// Components to add.
    pub add_components: Vec<ComponentId>,
    /// Components to remove.
    pub remove_components: Vec<ComponentId>,
    /// Related tasks to add.
    pub add_related: Vec<TaskReference>,
    /// Related tasks to remove.
    pub remove_related: Vec<TaskReference>,
    /// Requirements to add, as written (an ID or a Markdown link).
    pub add_requirements: Vec<String>,
    /// Requirements to remove.
    pub remove_requirements: Vec<String>,
    /// Use cases to add, as written.
    pub add_use_cases: Vec<String>,
    /// Use cases to remove.
    pub remove_use_cases: Vec<String>,
}

/// What `atm task edit` did: the task after it, the fields that changed (in the order they were changed), and the
/// vocabularies (for the components new files suggest).
#[derive(Debug, Clone)]
pub struct TaskEditReport {
    /// The task after the edit.
    pub task: Task,
    /// The names of the fields that changed, as the task file names them; nothing is written when none did.
    pub changed: Vec<&'static str>,
    /// The project's vocabularies.
    pub vocab: Vocabulary,
}

/// A task's edit from the page: the task after it and the fields that changed, the route's and the command's answer.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct TaskEditAnswer {
    pub task: Task,
    /// The fields that changed, as the task file names them; none when nothing did.
    #[specta(type = Vec<String>)]
    pub changed: Vec<&'static str>,
}

/// Apply the edit to `task` (a copy: the caller writes it back only when this succeeds), at `stamp`. Returns the fields
/// changed.
#[allow(clippy::too_many_lines)] // reason: one step per option
fn edit_task(
    work: &mut ChangeData,
    task: &mut Task,
    edit: &TaskEdit,
    archived: &mut ArchiveIndex,
    stamp: Instant,
) -> Result<Vec<&'static str>> {
    let vocab = Vocabulary::of_record(&work.record)?;
    // The features of its collection's policy the edit names (ADR-019)
    let collection = vocab.collection;
    if !matches!(edit.sprint, FieldChange::Keep) || !matches!(edit.release, FieldChange::Keep) {
        collection.require(Feature::Sprints)?;
    }
    if !matches!(edit.review, FieldChange::Keep) {
        collection.require(Feature::Reviews)?;
    }
    if edit.type_.is_some() || edit.priority.is_some() {
        collection.require(Feature::TypesAndPriorities)?;
    }
    let mut changed: Vec<&'static str> = Vec::new();
    let mut note = |field: &'static str, did: bool| {
        if did {
            changed.push(field);
        }
    };
    let task_id = task.id().cloned();
    let shown_id = task_id
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();

    if let Some(name) = &edit.name {
        note("name", task.set_name(name));
    }
    if let Some(description) = &edit.description {
        note("description", task.set_description(description));
    }
    match &edit.sprint {
        FieldChange::Keep => {}
        FieldChange::Remove => note("sprint", task.set_sprint(None, stamp)),
        FieldChange::Set(name) => {
            let sprint = open_sprint(&vocab, name)?;
            note("sprint", task.set_sprint(Some(&sprint), stamp));
        }
    }
    if let Some(type_) = &edit.type_ {
        check_known("type", type_, vocab.types.iter().map(|t| &t.id))?;
        note("type", task.set_type(type_));
    }
    if let Some(priority) = &edit.priority {
        check_known("priority", priority, vocab.priorities.iter().map(|p| &p.id))?;
        note("priority", task.set_priority(priority));
    }
    note(
        "files",
        task.edit_files(&edit.add_files, &edit.remove_files),
    );
    note(
        "labels",
        task.edit_labels(&edit.add_labels, &edit.remove_labels),
    );
    // An entry is an ID or a Markdown link to where it is defined (T-391): any text but an empty one
    for (what, add) in [
        ("requirement", &edit.add_requirements),
        ("use case", &edit.add_use_cases),
    ] {
        if add.iter().any(|v| v.trim().is_empty()) {
            return Err(Error::Invalid(format!("an empty {what} can't be added")));
        }
    }
    note(
        "requirements",
        task.edit_requirements(&edit.add_requirements, &edit.remove_requirements),
    );
    note(
        "use_cases",
        task.edit_use_cases(&edit.add_use_cases, &edit.remove_use_cases),
    );
    match &edit.release {
        FieldChange::Remove => note("release", task.unset_release()),
        FieldChange::Set(release) => {
            vocab.known_release(release)?;
            note("release", task.set_release(release));
        }
        FieldChange::Keep => {}
    }
    match edit.review {
        FieldChange::Remove => note("review", task.unset_review_mode()),
        FieldChange::Set(mode) => note("review", task.set_review_mode(mode)),
        FieldChange::Keep => {}
    }
    match edit.with_ {
        FieldChange::Remove => note("with", task.unset_with()),
        FieldChange::Set(with) => note("with", task.set_with(with)),
        FieldChange::Keep => {}
    }
    if edit.components_auto {
        let suggested = suggest_components(&vocab, &task.files());
        note("components", task.edit_components(&suggested, &[]));
    }
    check_components(&vocab, &edit.add_components)?;
    note(
        "components",
        task.edit_components(&edit.add_components, &edit.remove_components),
    );
    let known: HashSet<TaskId> = task_ids(&work.record).cloned().collect();
    // Another project's task was found there when it was named by its key (ADR-007 §7)
    let mut exists = |reference: &TaskReference| -> Result<bool> {
        match reference {
            TaskReference::Foreign(_) => Ok(true),
            TaskReference::Task(id) => Ok(known.contains(id) || archived.has(work, id)?),
        }
    };
    for other in &edit.add_related {
        if task_id.as_ref().is_some_and(|id| other == id) {
            return Err(Error::Invalid(format!(
                "{shown_id} can't be related to itself"
            )));
        }
        if !exists(other)? {
            return Err(Error::Invalid(format!(
                "{shown_id} can't be related to {other}, which doesn't exist"
            )));
        }
    }
    note(
        "related",
        task.edit_related(&edit.add_related, &edit.remove_related),
    );
    task.drop_empty_components();
    task.drop_empty_related();
    let mut missing = Vec::new();
    for dep in &edit.add_dependencies {
        if !exists(dep)? {
            missing.push(dep.to_string());
        }
    }
    if !missing.is_empty() {
        return Err(Error::Invalid(format!(
            "{shown_id} can't depend on {}, which doesn't exist",
            missing.join(", ")
        )));
    }
    if task_id
        .as_ref()
        .is_some_and(|id| edit.add_dependencies.iter().any(|d| d == id))
    {
        return Err(Error::Invalid(format!("{shown_id} can't depend on itself")));
    }
    note(
        "dependencies",
        task.edit_dependencies(&edit.add_dependencies, &edit.remove_dependencies),
    );
    Ok(changed)
}

/// `atm task edit`: change a task's definition (never its status), as the project's actor, as its collection's policy
/// allows (who edits, and when: ATM-1171).
///
/// # Errors
/// An unknown task (it says when the task is archived), an invalid value, a dependency that doesn't exist or makes a
/// cycle, what the policy refuses: nothing is written then.
pub fn edit_existing_task(
    project: &mut Project,
    task_id: &TaskId,
    edit: &TaskEdit,
) -> Result<TaskEditReport> {
    let before = project.store().get_task(task_id)?.cloned();
    let report = apply_edit(project, task_id, edit)?;
    if let Some(before) = before {
        crate::undo::record_edit(project, task_id, &before, &report.task);
    }
    Ok(report)
}

/// [`edit_existing_task`] without keeping it in the user's undo list: an undo or a redo, which the list moves itself.
///
/// # Errors
/// As [`edit_existing_task`].
pub(crate) fn apply_edit(
    project: &mut Project,
    task_id: &TaskId,
    edit: &TaskEdit,
) -> Result<TaskEditReport> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let collection = vocab.collection;
        collection.require_person(collection.policy().edit, actor.as_ref(), "edit a task")?;
        let mut archived = ArchiveIndex::default();
        let at = crate::lookup::task_at(work, task_id)?;
        let mut task = work.record.tasks()[at].clone();
        collection.require_editable(task.status().and_then(|s| vocab.kind_of_status(s)))?;
        let changed = edit_task(work, &mut task, edit, &mut archived, stamp)?;
        // The cycle check sees the task as edited
        let mut all: Vec<Task> = work.record.tasks().to_vec();
        all[at].clone_from(&task);
        if let Some(cycle) = find_cycle(&all.iter().collect::<Vec<_>>()) {
            return Err(Error::Invalid(format!(
                "these dependencies would make a cycle: {}",
                shown_cycle(&cycle)
            )));
        }
        if !changed.is_empty() {
            task.touch(actor.as_ref(), stamp);
            work.tasks()[at] = task.clone();
        }
        let vocab = Vocabulary::of_record(&work.record)?;
        Ok(TaskEditReport {
            task,
            changed,
            vocab,
        })
    })
}

/// What a label's rename changed: how many tasks follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelabeledTasks {
    /// The tasks in tasks.json that had it.
    pub tasks: usize,
    /// The archived tasks that had it.
    pub archived: usize,
}

/// The tasks in `list` with the label `from` get `to` in its place (one, if they had both); how many.
fn relabel_in(list: &mut [Task], from: &Label, to: &Label) -> usize {
    let mut n = 0;
    for task in list {
        if task.rename_label(from, to) {
            n += 1;
        }
    }
    n
}

/// `atm label rename` (T-499): the label `from` becomes `to` on every task that has it, in tasks.json and the archive,
/// and in `meta.labels` (a text or an entry's `id`). A task's `updated_at` stays, as for the other renames.
///
/// # Errors
/// The same label, a label no task has.
pub fn relabel(project: &mut Project, from: &Label, to: &Label) -> Result<RelabeledTasks> {
    if from == to {
        return Err(Error::Invalid(format!(
            "the label is already {}",
            quoted(from.as_str())
        )));
    }
    project.change(|work: &mut ChangeData| {
        let (tasks, archived) = crate::lookup::in_both(work, |list| relabel_in(list, from, to))?;
        if tasks + archived == 0 {
            return Err(no_task_with_label(from.as_str()));
        }
        work.record.rename_label(from, to);
        Ok(RelabeledTasks { tasks, archived })
    })
}

mod request;
pub use request::{TaskEditRequest, edit_by_request};

#[cfg(test)]
mod tests;
