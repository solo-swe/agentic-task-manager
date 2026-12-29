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

const DEFAULT_ID: (&str, usize) = ("T-", 3);

fn split_id(id: &str) -> Option<(&str, &str)> {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| id.split_at(id.len() - digits))
}

pub(crate) fn task_ids(record: &ProjectRecord) -> impl Iterator<Item = &TaskId> {
    record.tasks().iter().filter_map(Task::id)
}

fn id_format(record: &ProjectRecord) -> (String, usize) {
    let ids: Vec<&TaskId> = task_ids(record).collect();
    ids.iter()
        .rev()
        .find_map(|id| split_id(id.as_str()))
        .map_or((DEFAULT_ID.0.to_string(), DEFAULT_ID.1), |(p, d)| {
            (p.to_string(), d.len())
        })
}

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

pub(crate) fn next_free_number(record: &ProjectRecord) -> i64 {
    let (prefix, _) = id_format(record);
    next_number(record, &prefix)
}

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
    SprintId::parse(text).or_else(|_| Err(no_sprint(&project.data().vocabulary()?, text)))
}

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

fn new_task(
    vocab: &Vocabulary,
    given: &NewTask,
    actor: Option<&Actor>,
    stamp: Instant,
) -> Result<Task> {
    let missing = |what: &str| Error::Invalid(format!("a new task needs a {what}"));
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
        task.set_related(Vec::new());
    }
    Ok(task)
}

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

fn shown_cycle(cycle: &[&TaskId]) -> String {
    cycle
        .iter()
        .map(|id| id.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}

fn join(references: &[BatchReference]) -> String {
    references
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn placeholder_of(entries: &[NewTask], reference: &BatchReference) -> Option<usize> {
    entries
        .iter()
        .position(|e| e.placeholder.as_ref() == Some(reference))
}

fn add_tasks(
    work: &mut AddInput,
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
    if keys_format(work.record.info()) {
        return add_keyed_tasks(work, tasks, entries);
    }
    let ids = allocate_ids(&mut work.record, tasks.len())?;
    let rename = |reference: &BatchReference| -> Option<TaskId> {
        match placeholder_of(entries, reference) {
            Some(i) => Some(ids[i].clone()),
            None => TaskId::parse(reference.as_text()?).ok(),
        }
    };
    let existing: HashSet<TaskId> = task_ids(&work.record).cloned().collect();
    let archived: HashSet<&TaskId> = work.archive.iter().filter_map(Task::id).collect();
    let known = |id: &TaskId| existing.contains(id) || ids.contains(id) || archived.contains(id);
    for ((task, real), entry) in tasks.iter_mut().zip(&ids).zip(entries) {
        task.set_id(real);
        let mut missing = Vec::new();
        let mut found = Vec::new();
        for d in &entry.dependencies {
            match rename(d) {
                Some(id) if known(&id) => {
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
                    Some(id) if known(&id) => {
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
    work.record.tasks_mut().extend(tasks.iter().cloned());
    Ok(tasks)
}

fn add_keyed_tasks(
    work: &mut AddInput,
    mut tasks: Vec<Task>,
    entries: &[NewTask],
) -> Result<Vec<Task>> {
    let archive: Vec<Task> = work.archive.clone();
    let first = next_task_number(&work.record, &archive)?;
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
    let target = |reference: &BatchReference| -> Option<TaskId> {
        if let Some(i) = placeholder_of(entries, reference) {
            return Some(uuids[i].clone());
        }
        let found = resolve(
            work.record.info(),
            work.record.tasks(),
            &archive,
            reference.as_text()?,
        )
        .ok()?;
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
                .and_then(|t| key_of(work.record.info(), t))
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
    work.record.tasks_mut().extend(tasks.iter().cloned());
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
    crate::changes::retried(|| {
        let input = read_add(project, entries)?;
        let decision = decide_add(input, entries, actor.as_ref(), stamp)?;
        project.write_decision(decision)
    })
}

struct AddInput {
    record: ProjectRecord,
    archive: Vec<Task>,
}

fn read_add(project: &Project, entries: &[NewTask]) -> Result<AddInput> {
    let data = project.data();
    let settings = project.settings()?;
    let tasks = if keys_format(&settings) {
        let named: Vec<TaskId> = entries
            .iter()
            .flat_map(|e| e.dependencies.iter().chain(&e.related))
            .filter(|reference| placeholder_of(entries, reference).is_none())
            .filter_map(|reference| project.resolve_task(reference.as_text()?).ok())
            .collect();
        let mut tasks = data.tasks_with_ids(&named)?;
        tasks.extend(data.dependency_closure(&tasks)?);
        if let Some(highest) = data.highest_numbered()?
            && !tasks.iter().any(|t| t.id() == highest.id())
        {
            tasks.push(highest);
        }
        tasks
    } else {
        data.tasks(&atm_db::Query::new())?
    };
    Ok(AddInput {
        record: data.working_record(&settings, tasks)?,
        archive: data.archived_tasks()?,
    })
}

fn decide_add(
    mut input: AddInput,
    entries: &[NewTask],
    actor: Option<&Actor>,
    stamp: Instant,
) -> Result<crate::changes::Decision<NewTasks>> {
    let tasks = add_tasks(&mut input, entries, actor, stamp)?;
    let vocab = Vocabulary::of_record(&input.record)?;
    let writes = tasks
        .iter()
        .map(|task| {
            crate::changes::RecordWrite::CreateTask(
                atm_db::TaskPlace::Working,
                Box::new(task.clone()),
            )
        })
        .collect();
    Ok(crate::changes::Decision::writing(
        NewTasks { tasks, vocab },
        writes,
    ))
}

/// What `atm task edit` changes: what isn't given (`None`, or an empty list) changes nothing; `backlog` takes the task
/// out of its sprint; `components_auto` adds the components its files are in. An entry to remove that the task can't
/// hold (a label that isn't one) is simply not there to remove.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one of the command's flags"
)]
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

#[allow(clippy::too_many_lines, reason = "one step per option")]
fn edit_task(
    input: &EditInput,
    task: &mut Task,
    edit: &TaskEdit,
    stamp: Instant,
) -> Result<Vec<&'static str>> {
    let vocab = &input.vocabulary;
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
            let sprint = open_sprint(vocab, name)?;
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
        let suggested = suggest_components(vocab, &task.files());
        note("components", task.edit_components(&suggested, &[]));
    }
    check_components(vocab, &edit.add_components)?;
    note(
        "components",
        task.edit_components(&edit.add_components, &edit.remove_components),
    );
    let exists = |reference: &TaskReference| -> Result<bool> {
        match reference {
            TaskReference::Foreign(_) => Ok(true),
            TaskReference::Task(id) => Ok(input.existing.contains(id)),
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
    let before = project.read_task(task_id)?;
    let report = apply_edit(project, task_id, edit)?;
    if let Some(before) = before {
        crate::undo::record_edit(project, task_id, &before, &report.task);
    }
    Ok(report)
}

pub(crate) fn apply_edit(
    project: &mut Project,
    task_id: &TaskId,
    edit: &TaskEdit,
) -> Result<TaskEditReport> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    crate::changes::retried(|| {
        let input = read_edit(project, task_id, edit)?;
        let decision = decide_edit(input, edit, actor.as_ref(), stamp)?;
        project.write_decision(decision)
    })
}

struct EditInput {
    task: Task,
    vocabulary: Vocabulary,
    existing: HashSet<TaskId>,
    reachable: Vec<Task>,
}

fn read_edit(project: &Project, task_id: &TaskId, edit: &TaskEdit) -> Result<EditInput> {
    let data = project.data();
    let Some(task) = data.task(task_id)? else {
        let archived = data.archived_task(task_id)?.is_some();
        return Err(crate::lookup::no_task(task_id, archived));
    };
    let mut existing = HashSet::new();
    for reference in edit.add_dependencies.iter().chain(&edit.add_related) {
        if let TaskReference::Task(id) = reference
            && (data.task(id)?.is_some() || data.archived_task(id)?.is_some())
        {
            existing.insert(id.clone());
        }
    }
    let reachable = if edit.add_dependencies.is_empty() {
        Vec::new()
    } else {
        let mut linked = task.clone();
        linked.edit_dependencies(&edit.add_dependencies, &[]);
        data.dependency_closure(std::slice::from_ref(&linked))?
    };
    Ok(EditInput {
        task,
        vocabulary: data.vocabulary()?,
        existing,
        reachable,
    })
}

fn decide_edit(
    input: EditInput,
    edit: &TaskEdit,
    actor: Option<&atm_common::Actor>,
    stamp: Instant,
) -> Result<crate::changes::Decision<TaskEditReport>> {
    let vocab = &input.vocabulary;
    let collection = vocab.collection;
    collection.require_person(collection.policy().edit, actor, "edit a task")?;
    collection.require_editable(input.task.status().and_then(|s| vocab.kind_of_status(s)))?;
    let read = input.task.clone();
    let mut task = input.task.clone();
    let changed = edit_task(&input, &mut task, edit, stamp)?;
    let mut all: Vec<&Task> = vec![&task];
    all.extend(input.reachable.iter().filter(|t| t.id() != task.id()));
    if let Some(cycle) = find_cycle(&all) {
        return Err(Error::Invalid(format!(
            "these dependencies would make a cycle: {}",
            shown_cycle(&cycle)
        )));
    }
    let mut writes = Vec::new();
    if !changed.is_empty() {
        task.touch(actor, stamp);
        if let Some(id) = task.id() {
            writes.push(crate::changes::RecordWrite::UpdateTask(
                atm_db::TaskPlace::Working,
                id.clone(),
                crate::changes::FieldChanges::between(&read, &task),
            ));
        }
    }
    Ok(crate::changes::Decision::writing(
        TaskEditReport {
            task,
            changed,
            vocab: input.vocabulary,
        },
        writes,
    ))
}

/// What a label's rename changed: how many tasks follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelabeledTasks {
    /// The tasks in tasks.json that had it.
    pub tasks: usize,
    /// The archived tasks that had it.
    pub archived: usize,
}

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
    let holding = [atm_db::HeldValue::Label(from.clone())];
    crate::changes::change_holding(project, &holding, |work: &mut ChangeData| {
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
