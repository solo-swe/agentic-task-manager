//! The read commands (docs/layered-architecture.md §5.1): `task list` (`list_matching`, `task_views`) and
//! `task deps`. Reads never write.

use std::collections::{HashMap, HashSet};

use atm_common::quote::quoted;
use atm_common::rules::unfinished_dependencies;
use atm_common::search::SearchText;
use atm_common::task::Note;
use atm_common::task_page::{ListCount, TaskPage};
use atm_common::{
    Claim, Collection, ComponentId, Error, ForeignReference, Instant, Kind, Label, ReleaseId,
    Result, SprintId, StatusId, Task, TaskId, TaskReference, TaskResolution, TypeId, Vocabulary,
};
use serde::Serialize;

use crate::foreign::{ForeignTask, ForeignTasks};
use crate::project::Project;
use crate::waiting::{CodeReviewStanding, CodeReviewStatuses};
use crate::worktrees::ShownCopy;
use atm_common::review::{ReviewId, Status};
use atm_review::ReviewReach;

mod view;

pub use view::{DerivedFacts, TaskLink, TaskView};

/// What a read keeps (`atm task list`'s options, the page's filters: ATM-1234); what isn't given keeps everything.
/// Each list keeps a task with any of its values, every list together, as the page's filters do; an empty value is
/// none given.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of `atm task list`'s flags
pub struct Filters {
    /// Only these sprints' tasks (names, in any case).
    pub sprint: Vec<String>,
    /// Only tasks in no sprint.
    pub backlog: bool,
    /// Only tasks in these releases (their own, or their sprint's).
    pub release: Vec<String>,
    /// Only tasks in these components.
    pub component: Vec<String>,
    /// Only these statuses.
    pub status: Vec<String>,
    /// Only these types.
    pub type_: Vec<String>,
    /// Only these (effective) priorities.
    pub priority: Vec<String>,
    /// Only tasks at these stages (`in_pr`, `merged`: atm's [`task_stage`]).
    pub stage: Vec<String>,
    /// Only tasks with any of these labels.
    pub label: Vec<String>,
    /// Only tasks worked on by these actors.
    pub agent: Vec<String>,
    /// Only to-do tasks whose dependencies are done.
    pub ready: bool,
    /// Only blocked tasks and to-do tasks still waiting.
    pub blocked: bool,
    /// Only tasks in a PR that isn't recorded as merged.
    pub in_pr: bool,
    /// Only tasks done together with the user.
    pub with_user: bool,
    /// Only tasks with a question for the user ([`has_question_for_you`], ATM-1240: the inbox's *Waiting on you*).
    pub question_for_you: bool,
    /// The archive's tasks instead of the working ones.
    pub archived: bool,
    /// Only these tasks (ATM-1222: a task's details read by its key), each named by its ID or any reference people use
    /// (a key, an earlier prefix's key, an alias: ATM-1239, a key typed in the page's search); none named keeps every
    /// task, and one that names no task keeps none.
    pub only: Vec<TaskId>,
    /// Only tasks whose name, description, labels or notes' texts match this search (ATM-1166, ATM-1229): the working
    /// ones from the store's
    /// [`atm_db::Store::search`] (its index, where it keeps one), the archive's by the same syntax in memory.
    pub search: Option<SearchText>,
    /// Which part of what they keep [`task_views`] answers (ATM-1220): its order and page; all, by default. What it
    /// keeps is counted before the page is cut ([`task_page`]).
    pub page: TaskPage,
}

/// In PR: a recorded PR, not merged yet (DM-4.3): atm-common's one rule.
pub use atm_common::archive::in_open_pr;

/// Whether a question waits on the user in task `t`'s conversation (docs/inbox-replies-design.md §4, *Question for
/// you*): it is to do, an issue of its conversation is open, and no other project left it (whose requester answers
/// there).
#[must_use]
pub fn has_question_for_you(vocab: &Vocabulary, t: &Task) -> bool {
    t.kind(vocab) == Some(Kind::Todo)
        && t.from_project().is_none()
        && t.threads().iter().any(|thread| thread.open)
}

/// The IDs of the to-do tasks whose dependencies are all done (a dependency only in the archive is done).
///
/// # Errors
/// When the archive has to be read and can't be.
pub fn ready_ids(project: &Project) -> Result<HashSet<TaskId>> {
    ready_ids_of(project)
}

/// The archive's task with an ID, for the dependency rules (`rules::ArchivedTask`, ATM-667): an empty entry is none.
///
/// # Errors
/// When the archive has to be read and can't be.
pub(crate) fn archived_task(store: &dyn atm_db::Store, id: &TaskId) -> Result<Option<Task>> {
    Ok(store
        .get_archived_task(id)?
        .filter(|t| !t.is_empty())
        .cloned())
}

fn ready_ids_of(project: &Project) -> Result<HashSet<TaskId>> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let tasks = store.list_tasks()?;
    let archived = |id: &TaskId| archived_task(store, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    // The store's own answer, when it derives one (the sidedb store's query): only its tasks are judged by the rule
    let candidates: Option<HashSet<TaskId>> = store
        .ready_tasks()
        .transpose()?
        .map(|ids| ids.into_iter().collect());
    let mut ready = HashSet::new();
    for t in &tasks {
        let candidate = candidates
            .as_ref()
            .is_none_or(|c| t.id().is_some_and(|id| c.contains(id)));
        if candidate
            && t.kind(vocab) == Some(Kind::Todo)
            && unfinished_dependencies(vocab, &tasks, t, &archived, &foreign)?.is_empty()
            && let Some(id) = t.id()
        {
            ready.insert(id.clone());
        }
    }
    Ok(ready)
}

/// The sprints `--sprint` names, as the project spells them.
fn sprint_names(vocab: &Vocabulary, given: &[String]) -> Result<Vec<SprintId>> {
    given
        .iter()
        .map(|name| {
            SprintId::parse(name)
                .ok()
                .and_then(|name| vocab.find_sprint(&name))
                .map(|s| s.id().clone())
                .ok_or_else(|| {
                    let ids: Vec<&str> = vocab.sprints.iter().map(|s| s.id().as_str()).collect();
                    let known = if ids.is_empty() {
                        "none".to_string()
                    } else {
                        ids.join(", ")
                    };
                    Error::Invalid(format!("no sprint {}; the sprints: {known}", quoted(name)))
                })
        })
        .collect()
}

/// One of the page's filter groups (ATM-1234): a task is kept when every group keeps it, and a group keeps a task
/// with any of its values (every task, when none is given). The tally counts each group's values among the tasks the
/// other groups keep (its facets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterGroup {
    Sprint,
    Release,
    Component,
    Type,
    Status,
    Priority,
    Stage,
    Label,
    Agent,
}

impl FilterGroup {
    pub(crate) const ALL: [Self; 9] = [
        Self::Sprint,
        Self::Release,
        Self::Component,
        Self::Type,
        Self::Status,
        Self::Priority,
        Self::Stage,
        Self::Label,
        Self::Agent,
    ];
}

/// The values each filter group was given (SR-3.2, ATM-1234), `task list`'s and `project status`'s scope among them:
/// the sprints by their names, any of them or the backlog (`--backlog`: no sprint, or one the project doesn't have);
/// a task's release is its effective one (its own, else its sprint's), its priority its effective one.
pub(crate) struct FilterGroups {
    /// Each task's sprint as the sprints served with the tasks count it (ATM-1240: an unmigrated project's, its
    /// phase's), so the filter and its facet agree with the views' `derived.sprint`; a task in none isn't listed.
    sprint_of: HashMap<TaskId, SprintId>,
    sprint: Vec<SprintId>,
    backlog: bool,
    release: Vec<ReleaseId>,
    component: Vec<String>,
    type_: Vec<String>,
    status: Vec<String>,
    priority: Vec<String>,
    stage: Vec<String>,
    label: Vec<String>,
    agent: Vec<String>,
}

/// The values given, an empty one left out (an option given as an empty text keeps everything).
fn given(values: &[String]) -> Vec<String> {
    values.iter().filter(|v| !v.is_empty()).cloned().collect()
}

/// Whether a group given `values` keeps a task whose own are `own`: one of them is among the values, or none is given.
fn any_of<'a>(values: &[String], own: impl IntoIterator<Item = &'a str>) -> bool {
    values.is_empty() || own.into_iter().any(|o| values.iter().any(|v| v == o))
}

/// The value of the label and component groups that keeps a task with none (ATM-1237: the List's No label and No
/// component groups); the sprint group's is `backlog`.
pub const NO_VALUE: &str = ":none";

/// [`any_of`] for a group of a list field, where [`NO_VALUE`] keeps a task with an empty list.
fn any_of_list<'a>(values: &[String], own: impl IntoIterator<Item = &'a str>) -> bool {
    let mut own = own.into_iter().peekable();
    if own.peek().is_none() && values.iter().any(|v| v == NO_VALUE) {
        return true;
    }
    any_of(values, own)
}

impl FilterGroups {
    /// The groups of the filters, after checking that the sprints (those the views count: an unmigrated project's from
    /// its phases) and the releases they name exist.
    pub(crate) fn new(project: &Project, filters: &Filters) -> Result<Self> {
        let vocab = project.store().vocabulary()?;
        let release = given(&filters.release)
            .iter()
            .map(|name| Ok(vocab.release_named(name)?.id().clone()))
            .collect::<Result<Vec<_>>>()?;
        let planned = crate::sprints::planned_vocabulary(project)?;
        Ok(Self {
            sprint_of: crate::sprints::task_sprints(project)?
                .into_iter()
                .map(|(id, place)| (id, place.sprint))
                .collect(),
            sprint: sprint_names(&planned, &given(&filters.sprint))?,
            backlog: filters.backlog,
            release,
            component: given(&filters.component),
            type_: given(&filters.type_),
            status: given(&filters.status),
            priority: given(&filters.priority),
            stage: given(&filters.stage),
            label: given(&filters.label),
            agent: given(&filters.agent),
        })
    }

    /// Task `t`'s sprint, as the views count it; none for a task in no sprint, or one the project doesn't have.
    pub(crate) fn sprint_of(&self, t: &Task) -> Option<&SprintId> {
        t.id().and_then(|id| self.sprint_of.get(id))
    }

    /// The task `copy` shows judged as its linked working copy has it (ATM-1242): its sprint there, and in `ready`
    /// whether it is ready there.
    fn shown_from_copy(&mut self, copy: &ShownCopy, ready: &mut HashSet<TaskId>) {
        let Some(id) = copy.view.id() else { return };
        match &copy.view.derived.sprint {
            Some(sprint) => self.sprint_of.insert(id.clone(), sprint.clone()),
            None => self.sprint_of.remove(id),
        };
        if copy.view.derived.ready {
            ready.insert(id.clone());
        } else {
            ready.remove(id);
        }
    }

    /// Whether `group` keeps `t`.
    pub(crate) fn keeps(&self, group: FilterGroup, vocab: &Vocabulary, t: &Task) -> bool {
        match group {
            FilterGroup::Sprint => {
                let sprint = self.sprint_of(t);
                (self.sprint.is_empty() && !self.backlog)
                    || (self.backlog && sprint.is_none())
                    || sprint.is_some_and(|s| self.sprint.contains(s))
            }
            FilterGroup::Release => {
                self.release.is_empty()
                    || vocab
                        .effective_release(t)
                        .is_some_and(|r| self.release.contains(r))
            }
            FilterGroup::Component => {
                any_of_list(&self.component, t.components().map(ComponentId::as_str))
            }
            FilterGroup::Type => any_of(&self.type_, t.task_type().map(TypeId::as_str)),
            FilterGroup::Status => any_of(&self.status, t.status().map(StatusId::as_str)),
            FilterGroup::Priority => any_of(&self.priority, [vocab.priority_of(t).as_str()]),
            FilterGroup::Stage => any_of(&self.stage, task_stage(vocab, t)),
            FilterGroup::Label => any_of_list(&self.label, t.labels().map(Label::as_str)),
            FilterGroup::Agent => {
                self.agent.is_empty()
                    || t.worked_by()
                        .is_some_and(|w| self.agent.iter().any(|a| *w == a.as_str()))
            }
        }
    }

    /// The groups that don't keep `t`, in [`FilterGroup::ALL`]'s order, worked out as they are asked for.
    pub(crate) fn misses<'a>(
        &'a self,
        vocab: &'a Vocabulary,
        t: &'a Task,
    ) -> impl Iterator<Item = FilterGroup> + 'a {
        FilterGroup::ALL
            .into_iter()
            .filter(move |&group| !self.keeps(group, vocab, t))
    }

    /// Whether every group keeps `t`.
    pub(crate) fn keep_all(&self, vocab: &Vocabulary, t: &Task) -> bool {
        self.misses(vocab, t).next().is_none()
    }
}

/// Which tasks of a list a search keeps (ATM-1166).
pub(crate) enum SearchFilter<'a> {
    /// No search: every task.
    Everything,
    /// The working tasks the store's search found (its index, where it keeps one), asked once.
    Found(HashSet<TaskId>),
    /// The archive's tasks that match, by the same syntax: no store indexes its archive.
    Matching(&'a SearchText),
}

impl<'a> SearchFilter<'a> {
    /// The filter of `search` on `store`'s list (its archive's, with `archived`).
    ///
    /// # Errors
    /// When the store can't be searched.
    pub(crate) fn of(
        store: &dyn atm_db::Store,
        search: Option<&'a SearchText>,
        archived: bool,
    ) -> Result<Self> {
        Ok(match search {
            None => Self::Everything,
            Some(text) if archived => Self::Matching(text),
            Some(text) => Self::Found(store.search(text)?.into_iter().collect()),
        })
    }

    /// Whether it keeps `task`.
    pub(crate) fn keeps(&self, task: &Task) -> bool {
        match self {
            Self::Everything => true,
            Self::Found(ids) => task.id().is_some_and(|id| ids.contains(id)),
            Self::Matching(text) => text.finds(task),
        }
    }
}

/// The main working copy's tasks `main` with each of `copies` in its task's place, and the tasks only linked copies
/// have after them, by key (ATM-724: the board's tasks, each from where it got furthest).
fn merged<'p>(main: Vec<&'p Task>, copies: &'p [ShownCopy]) -> Vec<&'p Task> {
    if copies.is_empty() {
        return main;
    }
    let copy_of = |id: Option<&TaskId>| copies.iter().find(|c| id.is_some() && c.view.id() == id);
    let mut tasks: Vec<&Task> = main
        .iter()
        .map(|t| copy_of(t.id()).map_or(*t, |c| &c.view.task))
        .collect();
    let mut added: Vec<&Task> = copies
        .iter()
        .filter(|c| {
            !main
                .iter()
                .any(|t| t.id().is_some() && t.id() == c.view.id())
        })
        .map(|c| &c.view.task)
        .collect();
    atm_common::task_page::TaskOrder::Key.sort(
        &mut added,
        &atm_common::Vocabulary::default(),
        &HashSet::new(),
    );
    tasks.extend(added);
    tasks
}

/// `atm task list`: the tasks the filters keep, in the project's order (the archive's with `archived`).
///
/// # Errors
/// An unknown sprint or release (exit code 2); task data that can't be read.
pub fn list_matching<'p>(project: &'p Project, filters: &Filters) -> Result<Vec<&'p Task>> {
    let vocab = project.store().vocabulary()?;
    let (candidates, groups) = candidates(project, filters)?;
    Ok(candidates
        .into_iter()
        .filter(|t| groups.keep_all(vocab, t))
        .collect())
}

/// The tasks of the filters' list (the archive's with `archived`) that what isn't a filter group keeps (the search,
/// the tasks named, `ready`, `blocked`, `in_pr`, `with_user`), in the project's order, and the groups that judge them.
///
/// # Errors
/// As [`list_matching`].
pub(crate) fn candidates<'p>(
    project: &'p Project,
    filters: &Filters,
) -> Result<(Vec<&'p Task>, FilterGroups)> {
    candidates_among(project, filters, &[])
}

/// [`candidates`] among the working tasks as the board shows them (ATM-1242): each of `copies` in place of the main
/// working copy's task, judged by its own sprint and readiness there, one only linked copies have after the others.
///
/// # Errors
/// As [`list_matching`].
pub(crate) fn candidates_among<'p>(
    project: &'p Project,
    filters: &Filters,
    copies: &'p [ShownCopy],
) -> Result<(Vec<&'p Task>, FilterGroups)> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let mut groups = FilterGroups::new(project, filters)?;
    let mut ready = if filters.ready || filters.blocked {
        ready_ids(project)?
    } else {
        HashSet::new()
    };
    let source = if filters.archived {
        store.list_archived()?
    } else {
        for copy in copies {
            groups.shown_from_copy(copy, &mut ready);
        }
        merged(store.list_tasks()?, copies)
    };
    let found = SearchFilter::of(store, filters.search.as_ref(), filters.archived)?;
    // The tasks named, by their stored IDs: a reference that names none is kept as it is, and matches nothing
    let only: Vec<TaskId> = filters
        .only
        .iter()
        .map(|r| {
            project
                .resolve_task(r.as_str())
                .unwrap_or_else(|_| r.clone())
        })
        .collect();
    let mut kept = Vec::new();
    for t in source {
        if !found.keeps(t) {
            continue;
        }
        if !only.is_empty() && !t.id().is_some_and(|id| only.contains(id)) {
            continue;
        }
        let kind = t.kind(vocab);
        let in_ready = t.id().is_some_and(|id| ready.contains(id));
        let keep = (!filters.ready || in_ready)
            && (!filters.blocked
                || kind == Some(Kind::Blocked)
                || (kind == Some(Kind::Todo) && !in_ready))
            && (!filters.in_pr || in_open_pr(t))
            && (!filters.with_user || t.is_with_user())
            && (!filters.question_for_you || has_question_for_you(vocab, t));
        if keep {
            kept.push(t);
        }
    }
    Ok((kept, groups))
}

/// How a finished task ended (SR-2.8, ATM-719): its own resolution, else the default (`done` for a done task,
/// `wont_do` for a skipped one, as atm stores one only when it isn't the default); None while it isn't finished.
#[must_use]
pub fn task_resolution(vocab: &Vocabulary, task: &Task) -> Option<TaskResolution> {
    let own = task.resolution();
    match task.kind(vocab)? {
        Kind::Done => Some(own.unwrap_or(TaskResolution::Done)),
        Kind::Skipped => Some(own.unwrap_or(TaskResolution::WontDo)),
        _ => None,
    }
}

/// A done task's stage (DM-4.3): `done`, `in_pr` (a recorded PR, not merged) or `merged`; None for other kinds.
#[must_use]
pub fn task_stage(vocab: &Vocabulary, task: &Task) -> Option<&'static str> {
    if task.kind(vocab) != Some(Kind::Done) {
        return None;
    }
    if task.is_merged() {
        return Some("merged");
    }
    Some(if task.pull_request().is_some() {
        "in_pr"
    } else {
        "done"
    })
}

/// The other projects' tasks a task names (`<project id>:<UUID>` in `dependencies`, `related` or `duplicate_of`), by
/// reference, as [`crate::foreign::Lookup::view`] shows them.
fn foreign_views(task: &Task, lookup: &mut crate::foreign::Lookup) -> ForeignTasks {
    let mut out = ForeignTasks::default();
    for other in task
        .dependencies()
        .chain(task.related())
        .chain(task.duplicate_of())
        .filter_map(TaskReference::foreign)
    {
        if out.get(other).is_none() {
            let view = lookup.view(other);
            out.insert(other.clone(), view);
        }
    }
    out
}

/// Where the project's code reviews stand (ATM-621), read once for all the task views: each review's status by its
/// ID, and the references of those atm can't read (ATM-617). None in a project without reviews.
pub(crate) struct ReviewStatuses {
    by_id: std::collections::HashMap<ReviewId, Status>,
    unreadable: HashSet<String>,
    /// Where the store's reviews are the same: whether one it hasn't is another branch's or not synced yet
    reach: ReviewReach,
}

impl ReviewStatuses {
    pub(crate) fn of(project: &Project) -> Self {
        use crate::reviews::ReviewStore as _;
        let store = project.review_store();
        let by_id = store
            .list(&crate::reviews::ReviewFilter::default())
            .unwrap_or_default()
            .into_iter()
            .map(|review| (review.identity().id.clone(), review.data().status))
            .collect();
        let unreadable = store
            .unreadable()
            .unwrap_or_default()
            .into_iter()
            .map(|u| u.reference)
            .collect();
        Self {
            by_id,
            unreadable,
            reach: store.reach(),
        }
    }

    /// The statuses of task `t`'s code reviews (`code_reviews`: their IDs and references), by review ID: its status,
    /// or `unreadable`; one this working copy doesn't have is left out when it is another branch's, and is
    /// `not_synced` when every copy has the same reviews
    pub(crate) fn of_task(&self, t: &Task) -> CodeReviewStatuses {
        let mut out = CodeReviewStatuses::default();
        for link in t.code_reviews() {
            let Some(id) = link.id() else {
                continue;
            };
            if let Some(status) = self.by_id.get(id) {
                out.insert(id, CodeReviewStanding::Review(*status));
            } else if link
                .reference()
                .is_some_and(|r| self.unreadable.contains(r.0.as_str()))
            {
                out.insert(id, CodeReviewStanding::Unreadable);
            } else if self.reach == ReviewReach::EveryCopy {
                out.insert(id, CodeReviewStanding::NotSynced);
            }
        }
        out
    }
}

/// The tasks the filters keep, each with what atm derives for it (the REST API's tasks,
/// docs/layered-architecture.md §6.2): its kind, whether it is ready, the dependencies it waits for, who a blocked
/// task waits on, its effective priority, review mode and release, its stage, and whether it is archived.
///
/// # Errors
/// As [`list_matching`].
pub fn task_views(project: &Project, filters: &Filters) -> Result<Vec<TaskView>> {
    task_page(project, filters).map(|page| page.tasks)
}

/// A page of the tasks the filters keep, and what they keep before it is cut.
#[derive(Debug, Clone)]
pub struct TaskViewPage {
    /// The page's tasks, each with what atm derives for it.
    pub tasks: Vec<TaskView>,
    /// How many tasks the filters keep (ATM-1220).
    pub total: ListCount,
    /// Those tasks by the kind of their status (ATM-1237: a list group's "d of n done").
    pub kinds: crate::tally::KindCounts,
}

/// [`task_views`] of the filters' page (ATM-1220), with how many tasks the filters keep before it is cut and their
/// kinds. Only the page's tasks are worked out. The working tasks are the board's (ATM-1242): a task the board shows
/// from a linked working copy (its copy there got furthest, ATM-724) is its view there, saying where it is from.
///
/// # Errors
/// As [`list_matching`].
pub fn task_page(project: &Project, filters: &Filters) -> Result<TaskViewPage> {
    let copies = if filters.archived || project.collection() != Collection::Tasks {
        Vec::new()
    } else {
        crate::worktrees::shown_copies(project)
    };
    page_of(project, filters, &copies)
}

/// The tasks the filters keep among the working tasks with `copies` in their tasks' places ([`candidates_among`]), in
/// the project's order, and those by kind.
fn kept_among<'p>(
    project: &'p Project,
    filters: &Filters,
    copies: &'p [ShownCopy],
) -> Result<(Vec<&'p Task>, crate::tally::KindCounts)> {
    let vocab = project.store().vocabulary()?;
    let (candidates, groups) = candidates_among(project, filters, copies)?;
    let kept: Vec<&Task> = candidates
        .into_iter()
        .filter(|t| groups.keep_all(vocab, t))
        .collect();
    let mut kinds = crate::tally::KindCounts::default();
    for t in &kept {
        kinds.add(t.kind(vocab));
    }
    Ok((kept, kinds))
}

/// Each of `values` as `parse` reads it; none when one isn't (atm-lib then matches the texts in memory).
fn parsed<T>(values: &[String], parse: impl Fn(&str) -> Result<T>) -> Option<Vec<T>> {
    values.iter().map(|v| parse(v).ok()).collect()
}

/// A list field's group (labels, components) as the store filters it: its values, and [`NO_VALUE`] as none.
fn element_filter<T>(
    values: &[String],
    parse: impl Fn(&str) -> Result<T>,
) -> Option<atm_db::ElementFilter<T>> {
    let given = given(values);
    let (none, values): (Vec<String>, Vec<String>) = given.into_iter().partition(|v| v == NO_VALUE);
    Some(atm_db::ElementFilter {
        values: parsed(&values, parse)?,
        none: !none.is_empty(),
    })
}

/// The page of the working tasks the filters keep, from the store's index (ATM-1252), when every filter given is one a
/// store answers and the store answers it ([`atm_db::Store::task_page`]); none to page them in memory. The sprints
/// named are checked as in memory (an unknown one is refused), against `sprints` (a migrated project's vocabulary, read
/// without its tasks) or, with none, the sprints the views count.
///
/// # Errors
/// An unknown sprint; the store can't be read.
fn store_page(
    project: &Project,
    filters: &Filters,
    sprints: Option<&Vocabulary>,
) -> Result<Option<atm_db::TaskIdPage>> {
    let in_memory_only = filters.archived
        || !given(&filters.release).is_empty()
        || !given(&filters.stage).is_empty()
        || !given(&filters.agent).is_empty()
        || filters.in_pr
        || filters.with_user
        || filters.question_for_you;
    if in_memory_only {
        return Ok(None);
    }
    let store = project.store();
    let (Some(statuses), Some(types), Some(priorities), Some(labels), Some(components)) = (
        parsed(&given(&filters.status), StatusId::parse),
        parsed(&given(&filters.type_), TypeId::parse),
        parsed(&given(&filters.priority), atm_common::PriorityId::parse),
        element_filter(&filters.label, Label::parse),
        element_filter(&filters.component, ComponentId::parse),
    ) else {
        return Ok(None);
    };
    let named = given(&filters.sprint);
    let sprints = if named.is_empty() && !filters.backlog {
        None
    } else {
        let sprints = match sprints {
            Some(vocab) => sprint_names(vocab, &named)?,
            None => sprint_names(&crate::sprints::planned_vocabulary(project)?, &named)?,
        };
        Some(atm_db::SprintFilter {
            sprints,
            backlog: filters.backlog,
        })
    };
    // The tasks named, by their stored IDs (as `candidates_among`), and those a search found among them
    let named_tasks: Vec<TaskId> = filters
        .only
        .iter()
        .map(|r| {
            project
                .resolve_task(r.as_str())
                .unwrap_or_else(|_| r.clone())
        })
        .collect();
    let only = match &filters.search {
        Some(text) => Some(
            store
                .search(text)?
                .into_iter()
                .filter(|id| named_tasks.is_empty() || named_tasks.contains(id))
                .collect(),
        ),
        None if named_tasks.is_empty() => None,
        None => Some(named_tasks),
    };
    let query = atm_db::TaskPageQuery {
        statuses,
        types,
        priorities,
        labels,
        components,
        sprints,
        ready: filters.ready,
        blocked: filters.blocked,
        only,
        page: filters.page,
        ..atm_db::TaskPageQuery::of(project.collection())
    };
    store.task_page(&query).transpose()
}

/// The page's tasks, how many the filters keep, and those by kind: from the store's index where it answers
/// ([`store_page`], ATM-1252), else kept, ordered (by `ready`) and cut in memory. A linked working copy's tasks are only
/// atm-lib's to merge, so with `copies` it is always in memory.
///
/// # Errors
/// As [`list_matching`].
fn page_tasks<'p>(
    project: &'p Project,
    filters: &Filters,
    copies: &'p [ShownCopy],
    ready: &HashSet<TaskId>,
) -> Result<(Vec<&'p Task>, ListCount, crate::tally::KindCounts)> {
    let store = project.store();
    let answered = if copies.is_empty() {
        store_page(project, filters, None)?
    } else {
        None
    };
    if let Some(page) = answered {
        let mut matching = Vec::with_capacity(page.ids.len());
        for id in &page.ids {
            matching.extend(store.get_task(id)?);
        }
        let kinds = crate::tally::KindCounts::of_store(&page.kinds, page.without_kind);
        return Ok((matching, page.total, kinds));
    }
    let (kept, kinds) = kept_among(project, filters, copies)?;
    let (matching, total) = filters.page.of(kept, store.vocabulary()?, ready);
    Ok((matching, total, kinds))
}

/// The ready tasks' IDs: the working tasks' as the loop sees them, and the copies' ready where they were worked out.
fn ready_among(project: &Project, copies: &[ShownCopy]) -> Result<HashSet<TaskId>> {
    let mut ready = ready_ids(project)?;
    for copy in copies.iter().filter(|c| c.view.derived.ready) {
        ready.extend(copy.view.id().cloned());
    }
    Ok(ready)
}

/// The copy `t` is, when it is one of `copies` (the very task, not one of the same ID).
fn copy_of<'c>(copies: &'c [ShownCopy], t: &Task) -> Option<&'c ShownCopy> {
    copies
        .iter()
        .find(|c| std::ptr::eq(std::ptr::from_ref(&c.view.task), t))
}

/// [`task_page`] with the board's tasks from linked working copies given (`copies`): none for a working copy's own
/// views, which are worked out there.
///
/// # Errors
/// As [`list_matching`].
pub(crate) fn page_of(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
) -> Result<TaskViewPage> {
    if copies.is_empty()
        && let Some(page) = lazy_page(project, filters)?
    {
        return Ok(page);
    }
    let store = project.store();
    let vocab = store.vocabulary()?;
    let tasks = store.list_tasks()?;
    let ready = ready_among(project, copies)?;
    let archived = |id: &TaskId| archived_task(store, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    // The sprint each task is in, as the sprints served with the tasks count them (ATM-720): phases too, unmigrated
    let sprints = crate::sprints::task_sprints(project)?;
    let links = crate::tasks::Backlinks::of(&tasks);
    let record = store.record()?;
    let mut context = PageContext::of(
        project,
        filters,
        vocab,
        record,
        LinkTargets::of(store, record, vocab, &tasks),
    )?;
    // Counted, then ordered and cut to the page (ATM-1220): only the page's tasks are worked out below
    let (matching, total, kinds) = page_tasks(project, filters, copies, &ready)?;
    // Where their commits are, read for all of them at once (ATM-1165): three git runs, whatever their number
    context.locations = crate::commit_location::commit_locations(project, &matching);
    let mut views = Vec::new();
    for t in matching {
        // A linked working copy's: as it was worked out there, saying where it is from
        if let Some(copy) = copy_of(copies, t) {
            views.push(copy.shown());
            continue;
        }
        let waiting_for: Vec<TaskReference> = if t.kind(vocab) == Some(Kind::Todo) {
            unfinished_dependencies(vocab, &tasks, t, &archived, &foreign)?
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        } else {
            Vec::new()
        };
        let facts = TaskFacts {
            ready: t.id().is_some_and(|id| ready.contains(id)),
            place: t.id().and_then(|id| sprints.get(id)).cloned(),
            required_by: links.required_by(t),
            related_by: links.related_by(t),
            duplicated_by: links.duplicated_by(t),
            waiting_for,
        };
        views.push(context.view_of(t, facts)?);
    }
    Ok(TaskViewPage {
        tasks: views,
        total,
        kinds,
    })
}

/// What a page's view of a task derives from the other tasks, however the page read them: from the whole list, or from
/// the tasks the page's name and those naming them (ATM-1255).
struct TaskFacts {
    /// Ready by the loop's rule (a task a tolerant read found wrong never is: [`PageContext::view_of`])
    ready: bool,
    place: Option<crate::sprints::TaskSprint>,
    required_by: Vec<TaskId>,
    related_by: Vec<TaskId>,
    duplicated_by: Vec<TaskId>,
    waiting_for: Vec<TaskReference>,
}

/// What every view of a page reads: the project, its settings and vocabulary, its reviews, what a tolerant read found
/// wrong, what each inbox item became, the tasks a view's links name, and where the page's commits are.
struct PageContext<'p> {
    project: &'p Project,
    archived: bool,
    vocab: &'p Vocabulary,
    record: &'p atm_common::ProjectRecord,
    statuses: ReviewStatuses,
    troubled: HashMap<String, Vec<String>>,
    made: Option<std::collections::BTreeMap<u64, Vec<atm_common::TaskHandle>>>,
    targets: LinkTargets<'p>,
    lookup: crate::foreign::Lookup<'p>,
    locations: HashMap<TaskId, crate::commit_location::CommitLocation>,
}

impl<'p> PageContext<'p> {
    fn of(
        project: &'p Project,
        filters: &Filters,
        vocab: &'p Vocabulary,
        record: &'p atm_common::ProjectRecord,
        targets: LinkTargets<'p>,
    ) -> Result<Self> {
        Ok(Self {
            project,
            archived: filters.archived,
            vocab,
            record,
            statuses: ReviewStatuses::of(project),
            // A task a tolerant read found wrong (T-377) says so; what its broken fields would decide isn't decided
            troubled: if filters.archived {
                HashMap::new()
            } else {
                project.store().problems()?.tasks
            },
            // What each inbox item became: the tasks whose `from` names it by its item ID (`IN-<n>`), which names an
            // item of the inbox and nothing else
            made: if project.collection() == Collection::Inbox {
                Some(crate::inbox::made_from(project)?)
            } else {
                None
            },
            targets,
            lookup: crate::foreign::Lookup::of(project),
            locations: HashMap::new(),
        })
    }

    /// Task `t`'s view, from what the page read of the other tasks.
    fn view_of(&mut self, t: &Task, facts: TaskFacts) -> Result<TaskView> {
        let vocab = self.vocab;
        let kind = t.kind(vocab);
        let problems = t.id().and_then(|id| self.troubled.get(id.as_str()));
        let is_ready = facts.ready && problems.is_none();
        let place = facts.place.as_ref();
        // Where each of its code reviews stands (ATM-621), so its badge says so from the first load
        let review_statuses = self.statuses.of_task(t);
        // Who it waits on, whether it needs the user, whether agent work is left, and the review it waits on
        // (ATM-717): atm's one rule, so no front end works them out
        let answer = crate::waiting::of(
            vocab,
            t,
            crate::waiting::Context {
                ready: is_ready,
                waiting_for: &facts.waiting_for,
                in_scope: crate::waiting::in_active_scope(vocab, t),
            },
        );
        let mut derived = DerivedFacts {
            kind,
            work: crate::work::work_of(vocab, t, self.project.now()),
            sprint: place.map(|p| p.sprint.clone()),
            carried: place.map_or(0, |p| p.carried),
            in_closed_sprint: place.is_some_and(|p| p.closed)
                && !matches!(kind, Some(Kind::Done | Kind::Skipped)),
            resolution: task_resolution(vocab, t),
            required_by: facts.required_by,
            related_by: facts.related_by,
            duplicated_by: facts.duplicated_by,
            linked: Vec::new(),
            made_into: match &self.made {
                Some(made) => crate::inbox::made_into(self.project, t, made)?,
                None => None,
            },
            ready: is_ready,
            problems: problems.cloned(),
            waiting_on: t.waiting_on().filter(|_| kind == Some(Kind::Blocked)),
            priority: vocab.priority_of(t),
            effective_review: vocab.effective_review(t),
            effective_release: vocab.effective_release(t).cloned(),
            stage: task_stage(vocab, t),
            commit_location: t.id().and_then(|id| self.locations.remove(id)),
            archived: self.archived,
            from_worktree: None,
            // The other projects' tasks it names, so a front end shows them with only this project open
            foreign: foreign_views(t, &mut self.lookup),
            review: crate::waiting::review_of(t, &review_statuses),
            waiting: answer.waiting,
            needs_you: answer.needs_you,
            agent_work: answer.agent_work,
            review_statuses,
            waiting_for: facts.waiting_for,
        };
        derived.linked = self.targets.linked(t, &derived)?;
        Ok(TaskView {
            task: atm_common::keys::with_key(self.record, t),
            derived,
        })
    }
}

/// The IDs of this project's tasks `t` names: its dependencies, related tasks and the one it duplicates.
fn named_ids(t: &Task) -> impl Iterator<Item = &TaskId> {
    t.dependencies()
        .chain(t.related())
        .chain(t.duplicate_of())
        .filter_map(|r| match r {
            TaskReference::Task(id) => Some(id),
            TaskReference::Foreign(_) => None,
        })
}

/// [`page_of`] from the page's tasks alone (ATM-1255), for a store that answers the page and reads lazily (the sidedb
/// store's index, ATM-1252 and ATM-1254): the page's tasks read by ID, the tasks they name read by ID, and for each the
/// tasks naming it, never the whole list. Each view's readiness and what it waits for by the loop's rule over its
/// dependencies read so (one the store doesn't hold is missing, as the rule says; another project's is looked up
/// there), its sprint's place from the task alone. None, to work the page out from the whole list, for: another
/// collection than the tasks (an inbox item's views read what it became), the archive, tasks named (resolving a
/// reference reads the record), a project without sprints (an unmigrated one's are its phases, over every task), or a
/// store that doesn't answer.
///
/// # Errors
/// An unknown sprint named; the store can't be read.
fn lazy_page(project: &Project, filters: &Filters) -> Result<Option<TaskViewPage>> {
    let store = project.store();
    if project.collection() != Collection::Tasks || filters.archived || !filters.only.is_empty() {
        return Ok(None);
    }
    let Some(settings) = store.settings_record().transpose()? else {
        return Ok(None);
    };
    let vocab = Vocabulary::of_record(&settings)?;
    if vocab.sprints.is_empty() {
        return Ok(None);
    }
    let Some(page) = store_page(project, filters, Some(&vocab))? else {
        return Ok(None);
    };
    let read = |ids: &[TaskId]| -> Result<Option<Vec<Task>>> { store.read_tasks(ids).transpose() };
    let Some(page_tasks) = read(&page.ids)? else {
        return Ok(None);
    };
    let matching: Vec<&Task> = page
        .ids
        .iter()
        .filter_map(|id| page_tasks.iter().find(|t| t.id() == Some(id)))
        .collect();
    let mut wanted: Vec<TaskId> = Vec::new();
    for id in matching.iter().flat_map(|t| named_ids(t)) {
        if !wanted.contains(id) {
            wanted.push(id.clone());
        }
    }
    let named = read(&wanted)?.unwrap_or_default();
    let mut naming: HashMap<TaskId, Vec<Task>> = HashMap::new();
    for id in matching.iter().filter_map(|t| t.id()) {
        naming.insert(
            id.clone(),
            store.tasks_naming(id).transpose()?.unwrap_or_default(),
        );
    }
    // Every task read: what the rules and the views' links look up
    let known: Vec<&Task> = page_tasks
        .iter()
        .chain(&named)
        .chain(naming.values().flatten())
        .collect();
    let mut context = PageContext::of(
        project,
        filters,
        &vocab,
        &settings,
        LinkTargets::of(store, &settings, &vocab, &known),
    )?;
    context.locations = crate::commit_location::commit_locations(project, &matching);
    let archived = |id: &TaskId| archived_task(store, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let mut views = Vec::with_capacity(matching.len());
    for t in matching {
        let todo = t.kind(&vocab) == Some(Kind::Todo);
        let waiting_for: Vec<TaskReference> = if todo {
            unfinished_dependencies(&vocab, &known, t, &archived, &foreign)?
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        } else {
            Vec::new()
        };
        let namers: Vec<&Task> = t
            .id()
            .and_then(|id| naming.get(id))
            .map(|n| n.iter().collect())
            .unwrap_or_default();
        let links = crate::tasks::Backlinks::of(&namers);
        let facts = TaskFacts {
            ready: todo && waiting_for.is_empty(),
            place: crate::sprints::task_sprint(&vocab, t),
            required_by: links.required_by(t),
            related_by: links.related_by(t),
            duplicated_by: links.duplicated_by(t),
            waiting_for,
        };
        views.push(context.view_of(t, facts)?);
    }
    Ok(Some(TaskViewPage {
        tasks: views,
        total: page.total,
        kinds: crate::tally::KindCounts::of_store(&page.kinds, page.without_kind),
    }))
}

/// The project's tasks a view's links name, by ID (ATM-1239): a working task, else the archive's, looked up there
/// only for a link the working tasks don't have.
struct LinkTargets<'p> {
    working: std::collections::HashMap<&'p TaskId, &'p Task>,
    store: &'p dyn atm_db::Store,
    record: &'p atm_common::ProjectRecord,
    vocab: &'p atm_common::Vocabulary,
}

impl<'p> LinkTargets<'p> {
    /// The working tasks among `tasks`, the archive's in `store`, keyed by `record` and `vocab`.
    fn of(
        store: &'p dyn atm_db::Store,
        record: &'p atm_common::ProjectRecord,
        vocab: &'p atm_common::Vocabulary,
        tasks: &[&'p Task],
    ) -> Self {
        Self {
            working: tasks
                .iter()
                .filter_map(|t| t.id().map(|id| (id, *t)))
                .collect(),
            store,
            record,
            vocab,
        }
    }

    /// The tasks of this project `task` links, as [`DerivedFacts::linked`] lists them, from its facts' links read from
    /// their end: each once, itself left out, one in neither the working tasks nor the archive left out.
    fn linked(&self, task: &Task, facts: &DerivedFacts) -> Result<Vec<TaskLink>> {
        let own = |r: &TaskReference| match r {
            TaskReference::Task(id) => Some(id.clone()),
            TaskReference::Foreign(_) => None,
        };
        let all = task
            .dependencies()
            .filter_map(own)
            .chain(facts.required_by.iter().cloned())
            .chain(task.related().filter_map(own))
            .chain(facts.related_by.iter().cloned())
            .chain(task.duplicate_of().and_then(own))
            .chain(facts.duplicated_by.iter().cloned());
        let mut linked: Vec<TaskLink> = Vec::new();
        for id in all {
            if task.id() == Some(&id) || linked.iter().any(|l| l.id == id) {
                continue;
            }
            if let Some(t) = self.working.get(&id) {
                linked.push(TaskLink::of(id, t, false, self.record, self.vocab));
            } else if let Some(t) = archived_task(self.store, &id)? {
                linked.push(TaskLink::of(id, &t, true, self.record, self.vocab));
            }
        }
        Ok(linked)
    }
}

/// What a tolerant read found wrong with the project's task data as a whole (T-377): entries left out, the
/// vocabularies that fell back to their defaults. Empty for a strict read, which refuses such data instead.
///
/// # Errors
/// When the task data can't be read.
pub fn read_problems(project: &Project) -> Result<Vec<String>> {
    Ok(project.store().problems()?.file)
}

/// What a task is found by: its ID, name, description, type, labels and notes (T-258), in lowercase.
fn search_text(task: &Task) -> String {
    let strings: Vec<&str> = [
        task.id().map(TaskId::as_str),
        task.name(),
        task.description(),
        task.task_type().map(TypeId::as_str),
    ]
    .into_iter()
    .flatten()
    .chain(task.labels().map(Label::as_str))
    .chain(task.notes().filter_map(Note::text))
    .collect();
    strings.join(" ").to_lowercase()
}

/// The IDs of the working tasks (not the archive) in which every word of `query` appears, case-insensitively, in the
/// task's text or in `also` (the project's name, so it finds all of its tasks), in the project's order.
///
/// # Errors
/// Task data that can't be read.
pub fn search_tasks(project: &Project, query: &str, also: &str) -> Result<Vec<TaskId>> {
    let query = query.to_lowercase();
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let extra = also.to_lowercase();
    Ok(project
        .store()
        .list_tasks()?
        .into_iter()
        .filter_map(|t| {
            let id = t.id()?;
            let text = format!("{extra} {}", search_text(t));
            terms
                .iter()
                .all(|term| text.contains(term))
                .then(|| id.clone())
        })
        .collect())
}

/// The claims held at `now`: [`list_claims`] without those whose lease has run out, by the loop's rule (ATM-724,
/// [`Claim::holder`]), so the dashboard shows who works on what as atm sees it, by atm's clock.
#[must_use]
pub fn held_claims(project: &Project, now: Instant) -> Vec<Claim> {
    list_claims(project)
        .into_iter()
        .filter(|claim| claim.holder(now).is_some())
        .collect()
}

/// The project's claims that name their task, from every working copy, by task.
#[must_use]
pub fn list_claims(project: &Project) -> Vec<Claim> {
    let mut listed: Vec<Claim> = project
        .local_record()
        .read()
        .claims()
        .into_iter()
        .filter(|c| c.task().is_some())
        .collect();
    listed.sort_by(|a, b| a.task().cmp(&b.task()));
    listed
}

/// What `atm task deps` shows of a task: what it waits for, and what waits for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskDependencies {
    /// The task, as it was asked for.
    pub id: TaskId,
    /// Its dependencies, in its order.
    pub waits_for: Vec<LinkedTask>,
    /// The tasks that depend on it: the working ones, then the archived ones.
    pub waited_on_by: Vec<LinkedTask>,
}

/// A task on either side of a dependency, as `atm task deps` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkedTask {
    /// Its ID as written (a dependency) or its own (a dependent; none when it has none); another project's task by
    /// its key there.
    pub id: Option<String>,
    /// Its status (`…, archived` for an archived task; `missing` when it can't be found).
    pub status: Option<String>,
    /// Its name ("" when it has none, or can't be found).
    pub name: String,
    /// The `<project id>:<UUID>` written, for another project's task only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

impl LinkedTask {
    fn of(id: Option<&TaskId>, status: Option<String>, task: Option<&Task>) -> Self {
        Self {
            id: id.map(ToString::to_string),
            status,
            name: task.and_then(Task::name).unwrap_or_default().to_string(),
            reference: None,
        }
    }
}

/// `atm task deps`: what a task waits for, and what waits for it, archived tasks included (T-358). An archived task's
/// status says so (`done, archived`); an unknown dependency is `missing`; a task in both files is the `tasks.json`
/// one.
///
/// # Errors
/// `NotFound` when the task is neither a working nor an archived one; task data that can't be read.
pub fn task_dependencies(project: &Project, task_id: &TaskId) -> Result<TaskDependencies> {
    let store = project.store();
    let task = match store.get_task(task_id)?.filter(|t| !t.is_empty()) {
        Some(task) => task,
        None => store
            .get_archived_task(task_id)?
            .ok_or_else(|| Error::NotFound(format!("no task {task_id}")))?,
    };
    let tasks = store.list_tasks()?;
    // The last task with an ID, as a dict of them by ID has it
    let live = |id: &TaskId| tasks.iter().rev().find(|t| t.id() == Some(id)).copied();
    let archived_status = |t: &Task| {
        Some(format!(
            "{}, archived",
            t.status().map_or("None", StatusId::as_str)
        ))
    };
    let status = |t: &Task| t.status().map(ToString::to_string);
    let mut waits_for = Vec::new();
    // Another project's task (`<project id>:<UUID>`, ADR-007 §7), as the task's view shows it: by its key, with its
    // status there; `missing` only when its project isn't registered or hasn't it (ATM-861)
    let mut lookup = crate::foreign::Lookup::of(project);
    for d in task.dependencies() {
        let d = match d {
            TaskReference::Foreign(other) => {
                waits_for.push(foreign_dependency(other, &lookup.view(other)));
                continue;
            }
            TaskReference::Task(d) => d,
        };
        let entry = match live(d).filter(|t| !t.is_empty()) {
            Some(t) => LinkedTask::of(Some(d), status(t), Some(t)),
            None => match store.get_archived_task(d)?.filter(|t| !t.is_empty()) {
                Some(t) => LinkedTask::of(Some(d), archived_status(t), Some(t)),
                None => LinkedTask::of(Some(d), Some("missing".into()), None),
            },
        };
        waits_for.push(entry);
    }
    let depends_on_it = |t: &Task| t.dependencies().any(|d| d == task_id);
    let mut waited_on_by: Vec<LinkedTask> = tasks
        .iter()
        .filter(|t| depends_on_it(t))
        .map(|t| LinkedTask::of(t.id(), status(t), Some(t)))
        .collect();
    for t in store.list_archived()? {
        if t.id().is_none_or(|id| live(id).is_none()) && depends_on_it(t) {
            waited_on_by.push(LinkedTask::of(t.id(), archived_status(t), Some(t)));
        }
    }
    Ok(TaskDependencies {
        id: task_id.clone(),
        waits_for,
        waited_on_by,
    })
}

/// One `waits_for` entry for another project's task, from its [`crate::foreign::Lookup::view`]: by its key there (the
/// reference itself when it has none, or can't be found), with its status there (`…, archived` for an archived one;
/// `missing` when it can't be found) and the reference written.
pub(crate) fn foreign_dependency(reference: &ForeignReference, view: &ForeignTask) -> LinkedTask {
    let reference = reference.to_string();
    let Some((_, facts)) = view.found() else {
        return LinkedTask {
            id: Some(reference.clone()),
            status: Some("missing".into()),
            name: String::new(),
            reference: Some(reference),
        };
    };
    let id = facts
        .key
        .as_ref()
        .map_or_else(|| reference.clone(), |(key, _)| key.to_string());
    let status = facts.status.as_ref().map_or("None", StatusId::as_str);
    let status = if facts.archived {
        format!("{status}, archived")
    } else {
        status.to_string()
    };
    LinkedTask {
        id: Some(id),
        status: Some(status),
        name: facts.name.clone(),
        reference: Some(reference.clone()),
    }
}

#[cfg(test)]
mod tests;
