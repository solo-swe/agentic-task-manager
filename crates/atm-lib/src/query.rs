use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use atm_common::quote::quoted;
use atm_common::rules::unfinished_dependencies;
use atm_common::search::SearchText;
use atm_common::task::Note;
use atm_common::task_page::{ListCount, TaskOrder, TaskPage};
use atm_common::{
    Claim, Collection, ComponentId, Error, ForeignReference, Instant, Kind, Label, ReleaseId,
    Result, SprintId, StatusId, Task, TaskId, TaskReference, TaskResolution, TypeId, Vocabulary,
};
use serde::Serialize;

use atm_db::{Field, FieldValue, Query};

use crate::foreign::{ForeignTask, ForeignTasks};
use crate::project::{CollectionData, Project};
use crate::sprints::SprintPlan;
use crate::waiting::{CodeReviewStanding, CodeReviewStatuses};
use crate::worktrees::ShownCopy;
use atm_common::review::{ReviewId, Status};
use atm_review::ReviewReach;

mod view;

pub use view::{DerivedFacts, TaskLink, TaskView};

/// What a read keeps (`atm task list`'s options, the page's filters: ATM-1234); what isn't given keeps everything.
/// Each list keeps a task with any of its values, every list together, as the page's filters do; an empty value is
/// none given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one of `atm task list`'s flags"
)]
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

pub(crate) fn archived_task(data: &CollectionData<'_>, id: &TaskId) -> Result<Option<Task>> {
    Ok(data.archived_task(id)?.filter(|t| !t.is_empty()))
}

pub(crate) fn of_statuses(vocab: &Vocabulary, kind: Kind) -> Query {
    let statuses = vocab
        .statuses_of(kind)
        .into_iter()
        .map(|status| FieldValue::Text(status.as_str().to_owned()))
        .collect();
    Query::new().one_of(Field::named("status"), statuses)
}

fn ready_ids_of(project: &Project) -> Result<HashSet<TaskId>> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let archived = |id: &TaskId| archived_task(&data, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let candidates = match data.ready_tasks().transpose()? {
        Some(ids) => data.tasks_with_ids(&ids)?,
        None => data.tasks(&of_statuses(vocab, Kind::Todo))?,
    };
    let held = data.dependencies_of(&candidates)?;
    let tasks: Vec<&Task> = held.iter().collect();
    let mut ready = HashSet::new();
    for t in &candidates {
        if t.kind(vocab) == Some(Kind::Todo)
            && unfinished_dependencies(vocab, &tasks, t, &archived, &foreign)?.is_empty()
            && let Some(id) = t.id()
        {
            ready.insert(id.clone());
        }
    }
    Ok(ready)
}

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

pub(crate) struct FilterGroups {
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

fn given(values: &[String]) -> Vec<String> {
    values.iter().filter(|v| !v.is_empty()).cloned().collect()
}

fn any_of<'a>(values: &[String], own: impl IntoIterator<Item = &'a str>) -> bool {
    values.is_empty() || own.into_iter().any(|o| values.iter().any(|v| v == o))
}

/// The value of the label and component groups that keeps a task with none (ATM-1237: the List's No label and No
/// component groups); the sprint group's is `backlog`.
pub const NO_VALUE: &str = ":none";

fn any_of_list<'a>(values: &[String], own: impl IntoIterator<Item = &'a str>) -> bool {
    let mut own = own.into_iter().peekable();
    if own.peek().is_none() && values.iter().any(|v| v == NO_VALUE) {
        return true;
    }
    any_of(values, own)
}

impl FilterGroups {
    pub(crate) fn new(project: &Project, filters: &Filters, plan: &SprintPlan) -> Result<Self> {
        let vocab = &project.data().vocabulary()?;
        let release = given(&filters.release)
            .iter()
            .map(|name| Ok(vocab.release_named(name)?.id().clone()))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            sprint_of: plan
                .places
                .iter()
                .map(|(id, place)| (id.clone(), place.sprint.clone()))
                .collect(),
            sprint: sprint_names(&plan.vocabulary, &given(&filters.sprint))?,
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

    pub(crate) fn sprint_of(&self, t: &Task) -> Option<&SprintId> {
        t.id().and_then(|id| self.sprint_of.get(id))
    }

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

    pub(crate) fn misses<'a>(
        &'a self,
        vocab: &'a Vocabulary,
        t: &'a Task,
    ) -> impl Iterator<Item = FilterGroup> + 'a {
        FilterGroup::ALL
            .into_iter()
            .filter(move |&group| !self.keeps(group, vocab, t))
    }

    pub(crate) fn keep_all(&self, vocab: &Vocabulary, t: &Task) -> bool {
        self.misses(vocab, t).next().is_none()
    }
}

pub(crate) fn found_by(
    project: &Project,
    data: &CollectionData<'_>,
    text: &SearchText,
) -> Result<Vec<TaskId>> {
    let folder = project
        .root()
        .map(|root| root.to_string_lossy().into_owned())
        .unwrap_or_default();
    project.runtime().task_digests().found(&folder, data, text)
}

pub(crate) enum SearchFilter<'a> {
    Everything,
    Found(HashSet<TaskId>),
    Matching(&'a SearchText),
}

impl<'a> SearchFilter<'a> {
    pub(crate) fn of(
        project: &Project,
        data: &CollectionData<'_>,
        search: Option<&'a SearchText>,
        archived: bool,
    ) -> Result<Self> {
        Ok(match search {
            None => Self::Everything,
            Some(text) if archived => Self::Matching(text),
            Some(text) => Self::Found(found_by(project, data, text)?.into_iter().collect()),
        })
    }

    pub(crate) fn keeps(&self, task: &Task) -> bool {
        match self {
            Self::Everything => true,
            Self::Found(ids) => task.id().is_some_and(|id| ids.contains(id)),
            Self::Matching(text) => text.finds(task),
        }
    }
}

fn merged(main: Vec<Task>, copies: &[ShownCopy]) -> Vec<Task> {
    if copies.is_empty() {
        return main;
    }
    let copy_of = |id: Option<&TaskId>| copies.iter().find(|c| id.is_some() && c.view.id() == id);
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
    let added: Vec<Task> = added.into_iter().cloned().collect();
    let mut tasks: Vec<Task> = main
        .into_iter()
        .map(|t| copy_of(t.id()).map_or(t.clone(), |c| c.view.task.clone()))
        .collect();
    tasks.extend(added);
    tasks
}

/// `atm task list`: the tasks the filters keep, in the project's order (the archive's with `archived`).
///
/// # Errors
/// An unknown sprint or release (exit code 2); task data that can't be read.
pub fn list_matching(project: &Project, filters: &Filters) -> Result<Vec<Task>> {
    let vocab = &project.data().vocabulary()?;
    let (candidates, groups) = candidates(project, filters)?;
    Ok(candidates
        .into_iter()
        .filter(|t| groups.keep_all(vocab, t))
        .collect())
}

pub(crate) fn candidates(
    project: &Project,
    filters: &Filters,
) -> Result<(Vec<Task>, FilterGroups)> {
    let plan = crate::sprints::planned_task_sprints(project)?;
    candidates_among(project, filters, &[], &plan)
}

pub(crate) fn candidates_among(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
    plan: &SprintPlan,
) -> Result<(Vec<Task>, FilterGroups)> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let mut groups = FilterGroups::new(project, filters, plan)?;
    let mut ready = if filters.ready || filters.blocked {
        ready_ids(project)?
    } else {
        HashSet::new()
    };
    let source = if filters.archived {
        data.tasks(&Query::new().in_places(&[atm_db::TaskPlace::Archive]))?
    } else {
        for copy in copies {
            groups.shown_from_copy(copy, &mut ready);
        }
        merged(data.tasks(&Query::new())?, copies)
    };
    let found = SearchFilter::of(project, &data, filters.search.as_ref(), filters.archived)?;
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
        if !found.keeps(&t) {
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
            && (!filters.in_pr || in_open_pr(&t))
            && (!filters.with_user || t.is_with_user())
            && (!filters.question_for_you || has_question_for_you(vocab, &t));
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

pub(crate) struct ReviewStatuses {
    by_id: std::collections::HashMap<ReviewId, Status>,
    unreadable: HashSet<String>,
    reach: ReviewReach,
}

impl ReviewStatuses {
    pub(crate) fn of(project: &Project, tasks: &[&Task]) -> Self {
        use crate::reviews::ReviewStore as _;
        let store = project.review_store();
        let mut ids: Vec<ReviewId> = tasks
            .iter()
            .flat_map(|t| t.code_reviews())
            .filter_map(|link| link.id().cloned())
            .collect();
        ids.sort();
        ids.dedup();
        let report = store.statuses(&ids).unwrap_or_default();
        Self {
            by_id: report.statuses.into_iter().collect(),
            unreadable: report.unreadable.into_iter().collect(),
            reach: store.reach(),
        }
    }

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

/// A task as `atm task list` prints it: its key, what kind its status is and its effective priority, nothing else
/// derived. The key is worked out, as a stored task holds none (ADR-007 §1).
#[derive(Debug, Clone, PartialEq)]
pub struct ListedTask<'p> {
    pub task: Cow<'p, Task>,
    pub key: Option<atm_common::TaskKey>,
    pub kind: Option<Kind>,
    pub priority: atm_common::PriorityId,
}

/// The tasks the filters keep, in the page's order, as [`task_views`] gives them (the board's working tasks too), with
/// only what a list prints: no views, no commit places.
///
/// # Errors
/// As [`list_matching`].
pub fn listed_tasks<'p>(project: &'p Project, filters: &Filters) -> Result<Vec<ListedTask<'p>>> {
    let copies = if filters.archived || project.collection() != Collection::Tasks {
        Vec::new()
    } else {
        let _copies = atm_common::timings::phase("list: the working copies' tasks");
        crate::worktrees::shown_copies(project)
    };
    let ordered_by_readiness =
        filters.page.order == Some(atm_common::task_page::TaskOrder::ReadyFirst);
    let ready = if filters.ready || filters.blocked || ordered_by_readiness {
        let _ready = atm_common::timings::phase("list: the ready tasks");
        ready_among(project, &copies)?
    } else {
        HashSet::new()
    };
    let _paging = atm_common::timings::phase("list: the page's tasks");
    let data = project.data();
    let (vocab, settings) = (&data.vocabulary()?, data.settings(&project.settings()?));
    let listed = |task: Task| ListedTask {
        kind: task.kind(vocab),
        priority: vocab.priority_of(&task),
        key: atm_common::keys::key_of(&settings, &task),
        task: Cow::Owned(task),
    };
    Ok(listed_page(project, filters, &copies, &ready)?
        .into_iter()
        .map(listed)
        .collect())
}

fn page_cut(
    project: &Project,
    filters: &Filters,
    kept: &[Task],
    ready: &HashSet<TaskId>,
) -> Result<(Vec<Task>, ListCount)> {
    let vocab = &project.data().vocabulary()?;
    let refs: Vec<&Task> = kept.iter().collect();
    let (matching, total) = filters.page.of(refs, vocab, ready);
    Ok((matching.into_iter().cloned().collect(), total))
}

fn listed_page(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
    ready: &HashSet<TaskId>,
) -> Result<Vec<Task>> {
    if filters.page.size.is_some() || filters.search.is_some() {
        return Ok(page_tasks(project, filters, copies, ready)?.0);
    }
    let plan = crate::sprints::planned_task_sprints(project)?;
    let (kept, _) = kept_among(project, filters, copies, &plan)?;
    Ok(page_cut(project, filters, &kept, ready)?.0)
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
    page_of(
        project,
        filters,
        &shown_copies_for(project, filters.archived),
    )
}

/// [`task_page`] of each of `asked`, in their order: a board's columns. When all of them ask for the working tasks,
/// or all for the archive's, the pages its store can't answer are made from one read of the tasks.
///
/// # Errors
/// As [`task_page`]: the first page refused.
pub fn task_pages(project: &Project, asked: &[Filters]) -> Result<Vec<TaskViewPage>> {
    let archived = asked.iter().any(|f| f.archived);
    if archived && !asked.iter().all(|f| f.archived) {
        return asked.iter().map(|f| task_page(project, f)).collect();
    }
    pages_of(project, asked, &shown_copies_for(project, archived))
}

fn shown_copies_for(project: &Project, archived: bool) -> Vec<ShownCopy> {
    if archived || project.collection() != Collection::Tasks {
        return Vec::new();
    }
    let _copies = atm_common::timings::phase("list: the working copies' tasks");
    crate::worktrees::shown_copies(project)
}

fn kept_among(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
    plan: &SprintPlan,
) -> Result<(Vec<Task>, crate::tally::KindCounts)> {
    let vocab = &project.data().vocabulary()?;
    let (candidates, groups) = candidates_among(project, filters, copies, plan)?;
    let kept: Vec<Task> = candidates
        .into_iter()
        .filter(|t| groups.keep_all(vocab, t))
        .collect();
    let mut kinds = crate::tally::KindCounts::default();
    for t in &kept {
        kinds.add(t.kind(vocab));
    }
    Ok((kept, kinds))
}

fn parsed<T>(values: &[String], parse: impl Fn(&str) -> Result<T>) -> Option<Vec<T>> {
    values.iter().map(|v| parse(v).ok()).collect()
}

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
    let data = project.data();
    let migrated = sprints.is_some_and(|vocab| !vocab.sprints.is_empty());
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
            found_by(project, &data, text)?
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
        page: without_phases(filters.page, migrated),
        ..atm_db::TaskPageQuery::of(project.collection())
    };
    data.task_page(&query).transpose()
}

fn without_phases(page: TaskPage, migrated: bool) -> TaskPage {
    match page.order {
        Some(TaskOrder::Phase) if migrated => TaskPage {
            order: Some(TaskOrder::Key),
            ..page
        },
        _ => page,
    }
}

fn page_tasks(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
    ready: &HashSet<TaskId>,
) -> Result<(Vec<Task>, ListCount, crate::tally::KindCounts)> {
    let answered = if copies.is_empty() {
        store_page(project, filters, None)?
    } else {
        None
    };
    if let Some(page) = answered {
        let matching = project.data().tasks_with_ids(&page.ids)?;
        let kinds = crate::tally::KindCounts::of_store(&page.kinds, page.without_kind);
        return Ok((matching, page.total, kinds));
    }
    let plan = crate::sprints::planned_task_sprints(project)?;
    kept_page(project, filters, copies, ready, &plan)
}

fn kept_page(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
    ready: &HashSet<TaskId>,
    plan: &SprintPlan,
) -> Result<(Vec<Task>, ListCount, crate::tally::KindCounts)> {
    let (kept, kinds) = kept_among(project, filters, copies, plan)?;
    let (matching, total) = page_cut(project, filters, &kept, ready)?;
    Ok((matching, total, kinds))
}

fn ready_among(project: &Project, copies: &[ShownCopy]) -> Result<HashSet<TaskId>> {
    let mut ready = ready_ids(project)?;
    for copy in copies.iter().filter(|c| c.view.derived.ready) {
        ready.extend(copy.view.id().cloned());
    }
    Ok(ready)
}

fn copy_of<'c>(copies: &'c [ShownCopy], t: &Task) -> Option<&'c ShownCopy> {
    copies
        .iter()
        .find(|c| c.view.id().is_some() && c.view.id() == t.id())
}

pub(crate) fn page_of(
    project: &Project,
    filters: &Filters,
    copies: &[ShownCopy],
) -> Result<TaskViewPage> {
    pages_of(project, std::slice::from_ref(filters), copies)?
        .pop()
        .ok_or_else(|| atm_common::Error::failed("no page was made"))
}

fn pages_of(
    project: &Project,
    asked: &[Filters],
    copies: &[ShownCopy],
) -> Result<Vec<TaskViewPage>> {
    let mut pages = Vec::with_capacity(asked.len());
    for filters in asked {
        pages.push(if copies.is_empty() {
            lazy_page(project, filters)?
        } else {
            None
        });
    }
    if pages.iter().all(Option::is_some) {
        return Ok(pages.into_iter().flatten().collect());
    }
    let data = project.data();
    let preparing = atm_common::timings::phase("list: ready tasks, sprints, links, context");
    let vocab = &data.vocabulary()?;
    let held = data.tasks(&Query::new())?;
    let tasks: Vec<&Task> = held.iter().collect();
    let ready = ready_among(project, copies)?;
    let archived = |id: &TaskId| archived_task(&data, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let plan = crate::sprints::planned_task_sprints(project)?;
    let sprints = &plan.places;
    let links = crate::tasks::Backlinks::of(&tasks);
    let settings = &data.settings(&project.settings()?);
    drop(preparing);
    for (made, filters) in pages.iter_mut().zip(asked) {
        if made.is_some() {
            continue;
        }
        let paging = atm_common::timings::phase("list: the page's tasks");
        let (page, total, kinds) = kept_page(project, filters, copies, &ready, &plan)?;
        let matching: Vec<&Task> = page.iter().collect();
        drop(paging);
        let mut context = PageContext::of(
            project,
            filters,
            (vocab, settings),
            &matching,
            LinkTargets::of(&data, settings, vocab, &tasks),
        )?;
        {
            let _placing = atm_common::timings::phase("list: where their commits are");
            context.locations = crate::commit_location::commit_locations(project, &matching);
        }
        let _viewing = atm_common::timings::phase("list: each task's view");
        let mut views = Vec::new();
        for t in matching {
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
        *made = Some(TaskViewPage {
            tasks: views,
            total,
            kinds,
        });
    }
    Ok(pages.into_iter().flatten().collect())
}

struct TaskFacts {
    ready: bool,
    place: Option<crate::sprints::TaskSprint>,
    required_by: Vec<TaskId>,
    related_by: Vec<TaskId>,
    duplicated_by: Vec<TaskId>,
    waiting_for: Vec<TaskReference>,
}

struct PageContext<'p> {
    project: &'p Project,
    archived: bool,
    vocab: &'p Vocabulary,
    settings: &'p atm_common::Project,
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
        (vocab, settings): (&'p Vocabulary, &'p atm_common::Project),
        page: &[&Task],
        targets: LinkTargets<'p>,
    ) -> Result<Self> {
        Ok(Self {
            project,
            archived: filters.archived,
            vocab,
            settings,
            statuses: ReviewStatuses::of(project, page),
            troubled: if filters.archived {
                HashMap::new()
            } else {
                project.store().problems()?.tasks
            },
            made: if project.collection() == Collection::Inbox {
                Some(crate::inbox::made_for_items(project, page)?)
            } else {
                None
            },
            targets,
            lookup: crate::foreign::Lookup::of(project),
            locations: HashMap::new(),
        })
    }

    fn view_of(&mut self, t: &Task, facts: TaskFacts) -> Result<TaskView> {
        let vocab = self.vocab;
        let kind = t.kind(vocab);
        let problems = t.id().and_then(|id| self.troubled.get(id.as_str()));
        let is_ready = facts.ready && problems.is_none();
        let place = facts.place.as_ref();
        let review_statuses = self.statuses.of_task(t);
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
            task: atm_common::keys::with_key(self.settings, t),
            derived,
        })
    }
}

fn named_ids(t: &Task) -> impl Iterator<Item = &TaskId> {
    t.dependencies()
        .chain(t.related())
        .chain(t.duplicate_of())
        .filter_map(|r| match r {
            TaskReference::Task(id) => Some(id),
            TaskReference::Foreign(_) => None,
        })
}

fn lazy_page(project: &Project, filters: &Filters) -> Result<Option<TaskViewPage>> {
    let data = project.data();
    if filters.archived {
        return Ok(None);
    }
    let settings = data.settings(&project.settings()?);
    let vocab = &data.vocabulary()?;
    if project.collection() == Collection::Tasks && vocab.sprints.is_empty() {
        return Ok(None);
    }
    let asking = atm_common::timings::phase("list: the store's page");
    let Some(page) = store_page(project, filters, Some(vocab))? else {
        return Ok(None);
    };
    drop(asking);
    let paging = atm_common::timings::phase("list: the page's tasks");
    let reading = atm_common::timings::phase("list: the page's tasks read");
    let page_tasks = data.tasks_with_ids(&page.ids)?;
    drop(reading);
    let by_id: HashMap<&TaskId, &Task> = page_tasks
        .iter()
        .filter_map(|t| Some((t.id()?, t)))
        .collect();
    let matching: Vec<&Task> = page
        .ids
        .iter()
        .filter_map(|id| by_id.get(id).copied())
        .collect();
    let mut seen: HashSet<&TaskId> = HashSet::new();
    let wanted: Vec<TaskId> = matching
        .iter()
        .flat_map(|t| named_ids(t))
        .filter(|id| seen.insert(id))
        .cloned()
        .collect();
    let reading = atm_common::timings::phase("list: the tasks they name read");
    let named = data.tasks_with_ids(&wanted)?;
    drop(reading);
    let reading = atm_common::timings::phase("list: the tasks naming them read");
    let naming = data.tasks_naming(&page.ids)?;
    drop(reading);
    let known: Vec<&Task> = page_tasks.iter().chain(&named).chain(&naming).collect();
    let namers: Vec<&Task> = naming.iter().collect();
    let links = crate::tasks::Backlinks::of(&namers);
    let mut context = PageContext::of(
        project,
        filters,
        (vocab, &settings),
        &matching,
        LinkTargets::of(&data, &settings, vocab, &known),
    )?;
    drop(paging);
    {
        let _placing = atm_common::timings::phase("list: where their commits are");
        context.locations = crate::commit_location::commit_locations(project, &matching);
    }
    let archived = |id: &TaskId| archived_task(&data, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let _viewing = atm_common::timings::phase("list: each task's view");
    let mut views = Vec::with_capacity(matching.len());
    for t in matching {
        let todo = t.kind(vocab) == Some(Kind::Todo);
        let waiting_for: Vec<TaskReference> = if todo {
            unfinished_dependencies(vocab, &known, t, &archived, &foreign)?
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        } else {
            Vec::new()
        };
        let facts = TaskFacts {
            ready: todo && waiting_for.is_empty(),
            place: crate::sprints::task_sprint(vocab, t),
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

struct LinkTargets<'p> {
    working: std::collections::HashMap<&'p TaskId, &'p Task>,
    data: CollectionData<'p>,
    settings: &'p atm_common::Project,
    vocab: &'p atm_common::Vocabulary,
}

impl<'p> LinkTargets<'p> {
    fn of(
        data: &CollectionData<'p>,
        settings: &'p atm_common::Project,
        vocab: &'p atm_common::Vocabulary,
        tasks: &[&'p Task],
    ) -> Self {
        Self {
            working: tasks
                .iter()
                .filter_map(|t| t.id().map(|id| (id, *t)))
                .collect(),
            data: *data,
            settings,
            vocab,
        }
    }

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
                linked.push(TaskLink::of(id, t, false, self.settings, self.vocab));
            } else if let Some(t) = archived_task(&self.data, &id)? {
                linked.push(TaskLink::of(id, &t, true, self.settings, self.vocab));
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
        .data()
        .tasks(&Query::new())?
        .iter()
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
    let data = project.data();
    let task = match project.read_task(task_id)?.filter(|t| !t.is_empty()) {
        Some(task) => task,
        None => data
            .archived_task(task_id)?
            .ok_or_else(|| Error::NotFound(format!("no task {task_id}")))?,
    };
    let tasks = linked_tasks(&data, &task, task_id)?;
    let live = |id: &TaskId| tasks.iter().rev().find(|t| t.id() == Some(id));
    let archived_status = |t: &Task| {
        Some(format!(
            "{}, archived",
            t.status().map_or("None", StatusId::as_str)
        ))
    };
    let status = |t: &Task| t.status().map(ToString::to_string);
    let mut waits_for = Vec::new();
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
            None => match archived_task(&data, d)? {
                Some(t) => LinkedTask::of(Some(d), archived_status(&t), Some(&t)),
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
    let archived_dependents = Query::new().in_places(&[atm_db::TaskPlace::Archive]).eq(
        Field::named("dependencies"),
        FieldValue::Text(task_id.as_str().to_owned()),
    );
    for t in &data.tasks(&archived_dependents)? {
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

fn linked_tasks(data: &CollectionData<'_>, task: &Task, task_id: &TaskId) -> Result<Vec<Task>> {
    let dependencies: Vec<TaskId> = task
        .dependencies()
        .filter_map(|d| match d {
            TaskReference::Task(id) => Some(id.clone()),
            TaskReference::Foreign(_) => None,
        })
        .collect();
    let mut tasks = data.tasks_with_ids(&dependencies)?;
    for t in data.tasks_naming(std::slice::from_ref(task_id))? {
        if !tasks.iter().any(|held| held.id() == t.id()) {
            tasks.push(t);
        }
    }
    Ok(tasks)
}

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
