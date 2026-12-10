//! Adding tasks (the Python atm's `lib/edit.py`: `atm task add`, one task or many). IDs come from `meta.next_id`
//! inside the store's change, so two agents adding at once never get the same one (docs/v4/data-model.md DM-2.3).
//! Status and timestamps aren't given here: atm sets them.

use std::collections::{HashMap, HashSet};

use atm_common::components::{check_components, suggest_components};
use atm_common::ids::{new_task_uuid, task_key};
use atm_common::keys::{key_of, keys_format, next_task_number, resolve};
use atm_common::py::repr_str;
use atm_common::task::{ListField, TextField};
use atm_common::vocabulary::REVIEW_MODES;
use atm_common::{
    Actor, ComponentId, Error, Instant, Kind, ProjectKey, ProjectRecord, ReleaseId, Result, Sprint,
    SprintId, SprintState, Task, Vocabulary,
};
use atm_db::working::ChangeData;

use crate::project::Project;

mod new_task;

pub use new_task::{ComponentChoice, NewTask, TaskReference};

/// A project's ID pattern when it has no numbered task yet: `T-001`.
const DEFAULT_ID: (&str, usize) = ("T-", 3);

/// `(prefix, digits)` of an ID that ends in a number (`T-001`: `("T-", "001")`).
fn split_id(id: &str) -> Option<(&str, &str)> {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| id.split_at(id.len() - digits))
}

pub(crate) fn task_ids(record: &ProjectRecord) -> impl Iterator<Item = &str> {
    record.tasks().iter().filter_map(Task::id)
}

/// The project's ID pattern: the prefix and digit count of its last numbered task ID (`T-001`: `("T-", 3)`).
fn id_format(record: &ProjectRecord) -> (String, usize) {
    let ids: Vec<&str> = task_ids(record).collect();
    ids.iter()
        .rev()
        .find_map(|id| split_id(id))
        .map_or((DEFAULT_ID.0.to_string(), DEFAULT_ID.1), |(p, d)| {
            (p.to_string(), d.len())
        })
}

/// `meta.next_id`, but never behind the highest ID in the file (tasks added by hand, or by an older atm).
/// The number is a whole number `meta.next_id` can hold: an ID's digits past that are no number of the pattern.
fn next_number(record: &ProjectRecord, prefix: &str) -> i64 {
    let floor = task_ids(record)
        .filter_map(split_id)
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
fn allocate_ids(record: &mut ProjectRecord, count: usize) -> Vec<String> {
    let (prefix, width) = id_format(record);
    let first = next_number(record, &prefix);
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let ids = (0..count)
        .map(|n| format!("{prefix}{:0width$}", first.saturating_add(n)))
        .collect();
    record.set_next_id(first.saturating_add(count));
    ids
}

/// The label rule: lowercase letters, digits, `-` and `_`, at most 32 characters.
use atm_common::valid_label;

fn label_refused(shown: &str) -> Error {
    Error::Invalid(format!(
        "label {shown}: use lowercase letters, digits, - and _ (at most 32 characters)"
    ))
}

/// The labels a task is given, by `atm task add` or `atm task edit`: each one the label rule allows.
fn check_labels(labels: &[String]) -> Result<()> {
    match labels.iter().find(|label| !valid_label(label)) {
        Some(label) => Err(label_refused(&repr_str(label))),
        None => Ok(()),
    }
}

/// The ID of the sprint called `name`, which a task can be put in: it must exist and not be closed (SR-2.5).
pub(crate) fn open_sprint(vocab: &Vocabulary, name: &str) -> Result<SprintId> {
    let closed = |s: &Sprint| s.state() == SprintState::Closed;
    let Some(sprint) = vocab.find_sprint(name) else {
        let open: Vec<&str> = vocab
            .sprints
            .iter()
            .filter(|s| !closed(s))
            .map(|s| s.id().as_str())
            .collect();
        let known = if open.is_empty() {
            "none yet: atm sprint add".to_string()
        } else {
            open.join(", ")
        };
        return Err(Error::Invalid(format!(
            "no sprint {}; the open sprints: {known}",
            repr_str(name)
        )));
    };
    if closed(sprint) {
        return Err(Error::Invalid(format!(
            "the sprint {} is closed; a task can only go into a planned or active sprint",
            repr_str(sprint.id().as_str())
        )));
    }
    Ok(sprint.id().clone())
}

/// `with`: who the work is done together with; `user` for now (SR-6.5).
fn check_with(value: &str) -> Result<()> {
    if value == "user" {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "with {}: use user (work done together with the user)",
        repr_str(value)
    )))
}

/// `review`: one of the review modes.
fn check_review(value: &str) -> Result<()> {
    if REVIEW_MODES.contains(&value) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "review {}: use one of {}",
        repr_str(value),
        REVIEW_MODES.join(", ")
    )))
}

/// `value`, one of the project's `known` IDs of `what` (`type`, `priority`).
fn check_known<'a>(what: &str, value: &str, known: impl Iterator<Item = &'a str>) -> Result<()> {
    let known: Vec<&str> = known.collect();
    if known.contains(&value) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "unknown {what} {}; use one of {}",
        repr_str(value),
        known.join(", ")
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
    let required = |value: &Option<String>, what: &str| {
        value
            .clone()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Error::Invalid(format!("a new task needs a {what}")))
    };
    let name = required(&given.name, "name")?;
    let task_type = required(&given.task_type, "type")?;
    check_known(
        "type",
        &task_type,
        vocab.types.iter().map(|t| t.id.as_str()),
    )?;
    if let Some(priority) = &given.priority {
        check_known(
            "priority",
            priority,
            vocab.priorities.iter().map(|p| p.id.as_str()),
        )?;
    }
    let mut task = Task::draft(&name);
    task.set(TextField::Type, &task_type);
    if let Some(priority) = &given.priority {
        task.set(TextField::Priority, priority);
    }
    check_labels(&given.labels)?;
    if !given.labels.is_empty() {
        task.set_list(ListField::Labels, given.labels.clone());
    }
    task.set(
        TextField::Description,
        given.description.as_deref().unwrap_or_default(),
    );
    task.set_list(ListField::Requirements, given.requirements.clone());
    task.set_list(ListField::UseCases, given.use_cases.clone());
    task.set_status(&vocab.status_for(Kind::Todo, None)?);
    // Its dependencies name tasks of the file or placeholders of the batch: resolved once the new IDs are known
    // (add_tasks); here they take their place in the task's order
    task.set_list(ListField::Dependencies, Vec::new());
    task.set_list(ListField::Files, given.files.clone());
    task.mark_created(stamp, actor);
    if let Some(sprint) = &given.sprint {
        task.set_sprint(Some(&open_sprint(vocab, sprint.as_str())?), stamp);
    }
    if let Some(release) = &given.release {
        vocab.known_release(release.as_str())?;
        task.set_release(release);
    }
    // Auto (--components auto): the components its files are in (SR-2.7)
    let components: Vec<String> = match &given.components {
        ComponentChoice::Auto => suggest_components(vocab, task.list(ListField::Files)),
        ComponentChoice::Listed(ids) => {
            check_components(vocab, ids)?;
            ids.iter().map(ToString::to_string).collect()
        }
    };
    if !components.is_empty() {
        task.set_list(ListField::Components, components);
    }
    if let Some(review) = given.review.as_deref().filter(|r| !r.is_empty()) {
        check_review(review)?;
        task.set(TextField::ReviewMode, review);
    }
    if let Some(with) = given.with.as_deref().filter(|w| !w.is_empty()) {
        check_with(with)?;
        task.set(TextField::With, with);
    }
    if !given.related.is_empty() {
        // Resolved and checked once the new IDs are known (add_tasks); here it takes its place in the task's order
        task.set_list(ListField::Related, Vec::new());
    }
    Ok(task)
}

/// A dependency cycle among `tasks` (as a list of IDs), if there is one. Depth-first with an explicit stack, not
/// recursion: a chain of thousands of tasks (or a hostile file) can't overflow it (docs/security-review.md F12).
pub(crate) fn find_cycle(tasks: &[&Task]) -> Option<Vec<String>> {
    let mut order: Vec<String> = Vec::new();
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for t in tasks {
        let Some(id) = t.id() else {
            continue;
        };
        let list: Vec<String> = t.dependencies().map(String::from).collect();
        if deps.insert(id.to_string(), list).is_none() {
            order.push(id.to_string());
        }
    }
    let mut done: HashSet<&str> = HashSet::new();
    for start in &order {
        if done.contains(start.as_str()) {
            continue;
        }
        // `path` is the current chain, `on_path` its positions, `stack` where each one's dependencies are at
        let mut path: Vec<&str> = vec![start];
        let mut on_path: HashMap<&str, usize> = HashMap::from([(start.as_str(), 0)]);
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        while let Some((node, next)) = stack.last_mut() {
            let Some(dep) = deps[*node].get(*next).map(String::as_str) else {
                let node = path.pop().unwrap_or_default();
                on_path.remove(node);
                done.insert(node);
                stack.pop();
                continue;
            };
            *next += 1;
            if let Some(&at) = on_path.get(dep) {
                let mut cycle: Vec<String> = path[at..].iter().map(|s| (*s).to_string()).collect();
                cycle.push(dep.to_string());
                return Some(cycle);
            }
            if let Some((dep, _)) = deps.get_key_value(dep)
                && !done.contains(dep.as_str())
            {
                on_path.insert(dep, path.len());
                path.push(dep);
                stack.push((dep, 0));
            }
        }
    }
    None
}

/// The archived tasks' IDs, read from the change's own archive the first time something asks.
#[derive(Default)]
struct ArchiveIndex(Option<HashSet<String>>);

impl ArchiveIndex {
    fn has(&mut self, work: &mut ChangeData, id: &str) -> Result<bool> {
        if self.0.is_none() {
            let ids = task_ids(work.archive()?).map(String::from).collect();
            self.0 = Some(ids);
        }
        Ok(self.0.as_ref().is_some_and(|ids| ids.contains(id)))
    }
}

fn join(references: &[TaskReference]) -> String {
    references
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Which entry of the batch `reference` names by its placeholder, if one does.
fn placeholder_of(entries: &[NewTask], reference: &TaskReference) -> Option<usize> {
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
                TaskReference::Text(text) => repr_str(text),
                TaskReference::Other(shown) => shown.clone(),
            };
            return Err(Error::Invalid(format!(
                "placeholder ID {shown} is used twice"
            )));
        }
    }
    if keys_format(&work.record) {
        return add_keyed_tasks(work, tasks, entries);
    }
    let ids = allocate_ids(&mut work.record, tasks.len());
    // A placeholder named: the ID its entry gets; else the task named, as given (none for a value that isn't text)
    let rename = |reference: &TaskReference| -> Option<String> {
        match placeholder_of(entries, reference) {
            Some(i) => Some(ids[i].clone()),
            None => reference.as_text().map(String::from),
        }
    };
    let existing: HashSet<String> = task_ids(&work.record).map(String::from).collect();
    let known = |id: &str| existing.contains(id) || ids.iter().any(|n| n == id);
    let mut archived = ArchiveIndex::default();
    for ((task, real), entry) in tasks.iter_mut().zip(&ids).zip(entries) {
        task.set_id(real);
        let mut missing = Vec::new();
        let mut found = Vec::new();
        for d in &entry.dependencies {
            // An archived task is done: depending on it is fine, as atm doctor says (T-356)
            match rename(d) {
                Some(id) if known(&id) || archived.has(work, &id)? => found.push(id),
                Some(id) => missing.push(TaskReference::Text(id)),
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
        task.set_list(ListField::Dependencies, found);
        if !entry.related.is_empty() {
            let mut kept = Vec::new();
            for other in &entry.related {
                let id = rename(other);
                if id.as_deref() == Some(real.as_str()) {
                    return Err(Error::Invalid(format!("{real} can't be related to itself")));
                }
                match id {
                    Some(id) if known(&id) || archived.has(work, &id)? => kept.push(id),
                    _ => {
                        return Err(Error::Invalid(format!(
                            "{real} can't be related to {other}, which doesn't exist"
                        )));
                    }
                }
            }
            task.set_list(ListField::Related, kept);
        }
    }
    let all: Vec<&Task> = work.record.tasks().iter().chain(tasks.iter()).collect();
    if let Some(cycle) = find_cycle(&all) {
        return Err(Error::Invalid(format!(
            "these dependencies would make a cycle: {}",
            cycle.join(" -> ")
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
    let uuids: Vec<String> = tasks.iter().map(|_| new_task_uuid()).collect();
    let prefix = work
        .record
        .key()
        .map(ProjectKey::as_str)
        .unwrap_or_default()
        .to_string();
    let label = |n: usize| task_key(&prefix, first + n as u64);
    // A placeholder's UUID, or the UUID of the task a reference names; None when it names none
    let target = |reference: &TaskReference| -> Option<String> {
        if let Some(i) = placeholder_of(entries, reference) {
            return Some(uuids[i].clone());
        }
        let found = resolve(&work.record, &archive, reference.as_text()?).ok()?;
        found.task.id().map(String::from)
    };
    for ((n, task), entry) in tasks.iter_mut().enumerate().zip(entries) {
        task.set_id(&uuids[n]);
        task.set_number(first + n as u64);
        let mut deps = Vec::new();
        let mut missing = Vec::new();
        for d in &entry.dependencies {
            match target(d) {
                Some(uuid) => deps.push(uuid),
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
        task.set_list(ListField::Dependencies, deps);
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
                kept.push(uuid);
            }
            task.set_list(ListField::Related, kept);
        }
    }
    let all: Vec<&Task> = work.record.tasks().iter().chain(tasks.iter()).collect();
    if let Some(cycle) = find_cycle(&all) {
        let shown = |id: &str| {
            all.iter()
                .find(|t| t.id() == Some(id))
                .and_then(|t| key_of(&work.record, t))
                .unwrap_or_else(|| id.to_string())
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
/// The first entry that can't be added (no name or type, an unknown type, priority, sprint, release or component, a bad
/// label, review mode or `with`, a dependency that doesn't exist, a cycle): nothing is written then.
pub fn add_new_tasks(project: &mut Project, entries: &[NewTask]) -> Result<NewTasks> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let tasks = add_tasks(work, entries, actor.as_ref(), stamp)?;
        let vocab = Vocabulary::of_record(&work.record)?;
        Ok(NewTasks { tasks, vocab })
    })
}

/// What `atm task edit` changes: what isn't given (`None`, or an empty list) changes nothing; an empty `release`,
/// `review` or `with_` removes it; `backlog` takes the task out of its sprint; `components_auto` adds the components its
/// files are in.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags, as the Python atm has them
pub struct TaskEdit {
    /// A new name.
    pub name: Option<String>,
    /// A new description.
    pub description: Option<String>,
    /// The sprint to move it to.
    pub sprint: Option<String>,
    /// Out of its sprint, into the backlog.
    pub backlog: bool,
    /// A new type.
    pub type_: Option<String>,
    /// A new priority.
    pub priority: Option<String>,
    /// A new release (empty: none).
    pub release: Option<String>,
    /// A new review mode (empty: none).
    pub review: Option<String>,
    /// Who it is done together with (empty: no one).
    pub with_: Option<String>,
    /// Add the components its files are in.
    pub components_auto: bool,
    /// Files to add.
    pub add_files: Vec<String>,
    /// Files to remove.
    pub remove_files: Vec<String>,
    /// Dependencies to add.
    pub add_dependencies: Vec<String>,
    /// Dependencies to remove.
    pub remove_dependencies: Vec<String>,
    /// Labels to add.
    pub add_labels: Vec<String>,
    /// Labels to remove.
    pub remove_labels: Vec<String>,
    /// Components to add.
    pub add_components: Vec<String>,
    /// Components to remove.
    pub remove_components: Vec<String>,
    /// Related tasks to add.
    pub add_related: Vec<String>,
    /// Related tasks to remove.
    pub remove_related: Vec<String>,
    /// Requirements to add.
    pub add_requirements: Vec<String>,
    /// Requirements to remove.
    pub remove_requirements: Vec<String>,
    /// Use cases to add.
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
    /// The names of the fields that changed; nothing is written when none did.
    pub changed: Vec<String>,
    /// The project's vocabularies.
    pub vocab: Vocabulary,
}

/// Apply the edit to `task` (a copy: the caller writes it back only when this succeeds), at `stamp`. Returns the fields
/// changed.
#[allow(clippy::too_many_lines)] // reason: one step per option, in the order the Python edit_task applies them
fn edit_task(
    work: &mut ChangeData,
    task: &mut Task,
    edit: &TaskEdit,
    archived: &mut ArchiveIndex,
    stamp: Instant,
) -> Result<Vec<String>> {
    let vocab = Vocabulary::of_record(&work.record)?;
    let mut changed: Vec<String> = Vec::new();
    let task_id = task.id().unwrap_or_default().to_string();
    let set_field = |task: &mut Task, changed: &mut Vec<String>, field: TextField, value: &str| {
        if task.set(field, value) {
            changed.push(field.name().into());
        }
    };
    let edit_list = |task: &mut Task,
                     changed: &mut Vec<String>,
                     field: ListField,
                     add: &[String],
                     remove: &[String]| {
        if task.edit_list(field, add, remove) {
            changed.push(field.name().into());
        }
    };

    if let Some(name) = &edit.name {
        set_field(task, &mut changed, TextField::Name, name);
    }
    if let Some(description) = &edit.description {
        set_field(task, &mut changed, TextField::Description, description);
    }
    if edit.sprint.is_some() || edit.backlog {
        let sprint = match (&edit.sprint, edit.backlog) {
            (_, true) | (None, _) => None,
            (Some(name), false) => Some(open_sprint(&vocab, name)?),
        };
        if task.set_sprint(sprint.as_ref(), stamp) {
            changed.push("sprint".into());
        }
    }
    if let Some(type_) = &edit.type_ {
        check_known("type", type_, vocab.types.iter().map(|t| t.id.as_str()))?;
        set_field(task, &mut changed, TextField::Type, type_);
    }
    if let Some(priority) = &edit.priority {
        check_known(
            "priority",
            priority,
            vocab.priorities.iter().map(|p| p.id.as_str()),
        )?;
        set_field(task, &mut changed, TextField::Priority, priority);
    }
    edit_list(
        task,
        &mut changed,
        ListField::Files,
        &edit.add_files,
        &edit.remove_files,
    );
    check_labels(&edit.add_labels)?;
    edit_list(
        task,
        &mut changed,
        ListField::Labels,
        &edit.add_labels,
        &edit.remove_labels,
    );
    // An entry is an ID or a Markdown link to where it is defined (T-391): any text but an empty one
    for (field, what, add, remove) in [
        (
            ListField::Requirements,
            "requirement",
            &edit.add_requirements,
            &edit.remove_requirements,
        ),
        (
            ListField::UseCases,
            "use case",
            &edit.add_use_cases,
            &edit.remove_use_cases,
        ),
    ] {
        if add.iter().any(|v| atm_common::py::strip(v).is_empty()) {
            return Err(Error::Invalid(format!("an empty {what} can't be added")));
        }
        edit_list(task, &mut changed, field, add, remove);
    }
    match edit.release.as_deref() {
        Some("") => {
            if task.unset_release() {
                changed.push("release".into());
            }
        }
        Some(release) => {
            vocab.known_release(release)?;
            if task.set_release(&ReleaseId::parse(release)?) {
                changed.push("release".into());
            }
        }
        None => {}
    }
    for (field, value) in [
        (TextField::ReviewMode, &edit.review),
        (TextField::With, &edit.with_),
    ] {
        match value.as_deref() {
            Some("") => {
                if task.unset(field) {
                    changed.push(field.name().into());
                }
            }
            Some(value) => {
                match field {
                    TextField::ReviewMode => check_review(value)?,
                    _ => check_with(value)?,
                }
                set_field(task, &mut changed, field, value);
            }
            None => {}
        }
    }
    if edit.components_auto {
        let suggested = suggest_components(&vocab, task.list(ListField::Files));
        edit_list(task, &mut changed, ListField::Components, &suggested, &[]);
    }
    let components = edit
        .add_components
        .iter()
        .map(|c| ComponentId::parse(c))
        .collect::<Result<Vec<_>>>()?;
    check_components(&vocab, &components)?;
    edit_list(
        task,
        &mut changed,
        ListField::Components,
        &edit.add_components,
        &edit.remove_components,
    );
    let known: HashSet<String> = task_ids(&work.record).map(String::from).collect();
    for other in &edit.add_related {
        if *other == task_id {
            return Err(Error::Invalid(format!(
                "{task_id} can't be related to itself"
            )));
        }
        // Another project's task was found there when it was named by its key (ADR-007 §7)
        if !known.contains(other)
            && !atm_common::rules::is_foreign_reference(other)
            && !archived.has(work, other)?
        {
            return Err(Error::Invalid(format!(
                "{task_id} can't be related to {other}, which doesn't exist"
            )));
        }
    }
    edit_list(
        task,
        &mut changed,
        ListField::Related,
        &edit.add_related,
        &edit.remove_related,
    );
    for field in [ListField::Components, ListField::Related] {
        task.drop_empty_list(field);
    }
    let mut missing = Vec::new();
    for dep in &edit.add_dependencies {
        if !known.contains(dep)
            && !atm_common::rules::is_foreign_reference(dep)
            && !archived.has(work, dep)?
        {
            missing.push(dep.clone());
        }
    }
    if !missing.is_empty() {
        return Err(Error::Invalid(format!(
            "{task_id} can't depend on {}, which doesn't exist",
            missing.join(", ")
        )));
    }
    if edit.add_dependencies.contains(&task_id) {
        return Err(Error::Invalid(format!("{task_id} can't depend on itself")));
    }
    edit_list(
        task,
        &mut changed,
        ListField::Dependencies,
        &edit.add_dependencies,
        &edit.remove_dependencies,
    );
    Ok(changed)
}

/// `atm task edit`: change a task's definition (never its status), as the project's actor.
///
/// # Errors
/// An unknown task (it says when the task is archived), an invalid value, a dependency that doesn't exist or makes a
/// cycle: nothing is written then.
pub fn edit_existing_task(
    project: &mut Project,
    task_id: &str,
    edit: &TaskEdit,
) -> Result<TaskEditReport> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let mut archived = ArchiveIndex::default();
        let at = crate::lookup::task_at(work, task_id)?;
        let mut task = work.record.tasks()[at].clone();
        let changed = edit_task(work, &mut task, edit, &mut archived, stamp)?;
        // The cycle check sees the task as edited
        let mut all: Vec<Task> = work.record.tasks().to_vec();
        all[at].clone_from(&task);
        if let Some(cycle) = find_cycle(&all.iter().collect::<Vec<_>>()) {
            return Err(Error::Invalid(format!(
                "these dependencies would make a cycle: {}",
                cycle.join(" -> ")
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
fn relabel_in(list: &mut [Task], from: &str, to: &str) -> usize {
    let mut n = 0;
    for task in list {
        if task.rename_in(ListField::Labels, from, to) {
            n += 1;
        }
    }
    n
}

/// `atm label rename` (T-499): the label `from` becomes `to` on every task that has it, in tasks.json and the archive,
/// and in `meta.labels` (a text or an entry's `id`). A task's `updated_at` stays, as for the other renames.
///
/// # Errors
/// A new label that breaks the rule, the same label, a label no task has.
pub fn relabel(project: &mut Project, from: &str, to: &str) -> Result<RelabeledTasks> {
    if !valid_label(to) {
        return Err(Error::Invalid(format!(
            "label {}: use lowercase letters, digits, - and _ (at most 32 characters)",
            repr_str(to)
        )));
    }
    if from == to {
        return Err(Error::Invalid(format!(
            "the label is already {}",
            repr_str(from)
        )));
    }
    project.change(|work: &mut ChangeData| {
        let (tasks, archived) = crate::lookup::in_both(work, |list| relabel_in(list, from, to))?;
        if tasks + archived == 0 {
            return Err(Error::Invalid(format!(
                "no task has the label {}",
                repr_str(from)
            )));
        }
        work.record.rename_label(from, to);
        Ok(RelabeledTasks { tasks, archived })
    })
}

#[cfg(test)]
mod tests;
