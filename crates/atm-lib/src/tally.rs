//! What the page's header, scope bar and filters count and offer (ATM-1221), worked out here rather than from every
//! task loaded into the page: the tasks in each sprint and the backlog, by kind, and the values each filter can choose.
//! The working tasks and the archive's are tallied apart, as the page shows the archive only when asked.

use std::collections::{BTreeMap, BTreeSet};

use atm_common::task_page::{ListCount, TaskPage};
use atm_common::{
    Actor, ComponentId, Instant, Kind, Label, PriorityId, ReleaseId, Result, SprintId, StatusId,
    Task, TaskResolution, TypeId, Vocabulary,
};
use serde::Serialize;

use crate::project::Project;
use crate::query::{
    FilterGroup, FilterGroups, Filters, TaskView, candidates_among, task_stage, task_views,
};

/// The working tasks' tally and the archive's (an empty one where the store keeps no archive).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskTallies {
    pub working: TaskTally,
    pub archived: TaskTally,
}

/// One list's tasks counted: in all, by sprint, and the values its filters offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskTally {
    pub tasks: ListCount,
    /// Each sprint holding some of its tasks, in the sprints' name order; the backlog's (no sprint) last.
    pub sprints: Vec<SprintTally>,
    pub values: FilterValues,
    /// When its first task was created (ATM-1225: where the timeline's All starts); none without a creation time.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub first_created: Option<Instant>,
    /// How many problems a tolerant read found in its tasks (T-377), for the status bar.
    pub problems: ListCount,
    /// Its finished tasks by how they ended (ATM-1230: the progress widget's "Not done"), each resolution as atm says
    /// it (a done task's default `done`, a skipped one's `wont_do`), in the order first met.
    pub resolutions: Vec<ValueUse<TaskResolution>>,
    /// Each filter group's values counted among the tasks the page's filters keep but for that group's own (ATM-1234:
    /// what choosing one more value would give); every task's, without filters.
    pub facets: FilterFacets,
}

/// The filters' facets (ATM-1234), group by group as the page's filters name them. A task's values are those the
/// filters judge: its sprint (none, the backlog: no sprint or one the project doesn't have), its effective release and
/// priority, its stage, who worked on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct FilterFacets {
    /// How many tasks every group keeps (ATM-1237: the filters' "N of M tasks").
    pub matching: ListCount,
    pub sprint: Facet<SprintId>,
    pub release: Facet<ReleaseId>,
    pub component: Facet<ComponentId>,
    #[serde(rename = "type")]
    pub type_id: Facet<TypeId>,
    pub status: Facet<StatusId>,
    pub priority: Facet<PriorityId>,
    pub stage: Facet<String>,
    pub label: Facet<Label>,
    pub agent: Facet<Actor>,
}

/// One filter group's facet: how many tasks the other groups keep, each of the group's values among them, once per
/// task, sorted by value, and how many of them have no value in it (ATM-1237: No label, No component, the backlog).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Facet<T> {
    pub tasks: ListCount,
    pub values: Vec<ValueUse<T>>,
    pub none: ListCount,
}

impl<T> Default for Facet<T> {
    fn default() -> Self {
        Self {
            tasks: ListCount::default(),
            values: Vec::new(),
            none: ListCount::default(),
        }
    }
}

/// A facet being counted: its tasks, each value's, and those with none.
struct FacetCount<T> {
    tasks: usize,
    values: BTreeMap<T, usize>,
    none: usize,
}

impl<T: Ord> FacetCount<T> {
    fn new() -> Self {
        Self {
            tasks: 0,
            values: BTreeMap::new(),
            none: 0,
        }
    }

    /// One more task, with `values` (none: one with no value).
    fn add(&mut self, values: impl IntoIterator<Item = T>) {
        self.tasks += 1;
        if count(&mut self.values, values) == 0 {
            self.none += 1;
        }
    }

    fn facet(self) -> Facet<T> {
        Facet {
            tasks: ListCount::of_len(self.tasks),
            values: uses(self.values),
            none: ListCount::of_len(self.none),
        }
    }
}

/// The facets being counted, a [`FacetCount`] per group.
struct FacetCounts {
    matching: usize,
    sprint: FacetCount<SprintId>,
    release: FacetCount<ReleaseId>,
    component: FacetCount<ComponentId>,
    type_id: FacetCount<TypeId>,
    status: FacetCount<StatusId>,
    priority: FacetCount<PriorityId>,
    stage: FacetCount<String>,
    label: FacetCount<Label>,
    agent: FacetCount<Actor>,
}

impl FacetCounts {
    fn new() -> Self {
        Self {
            matching: 0,
            sprint: FacetCount::new(),
            release: FacetCount::new(),
            component: FacetCount::new(),
            type_id: FacetCount::new(),
            status: FacetCount::new(),
            priority: FacetCount::new(),
            stage: FacetCount::new(),
            label: FacetCount::new(),
            agent: FacetCount::new(),
        }
    }

    /// Task `t` counted in `group`'s facet, with its values in that group (its sprint as `groups` judge it).
    fn add(&mut self, group: FilterGroup, vocab: &Vocabulary, groups: &FilterGroups, t: &Task) {
        match group {
            FilterGroup::Sprint => self.sprint.add(groups.sprint_of(t).cloned()),
            FilterGroup::Release => self.release.add(vocab.effective_release(t).cloned()),
            FilterGroup::Component => self.component.add(t.components().cloned()),
            FilterGroup::Type => self.type_id.add(t.task_type().cloned()),
            FilterGroup::Status => self.status.add(t.status().cloned()),
            FilterGroup::Priority => self.priority.add([vocab.priority_of(t).clone()]),
            FilterGroup::Stage => self.stage.add(task_stage(vocab, t).map(str::to_string)),
            FilterGroup::Label => self.label.add(t.labels().cloned()),
            FilterGroup::Agent => self.agent.add(t.worked_by().cloned()),
        }
    }

    fn facets(self) -> FilterFacets {
        FilterFacets {
            matching: ListCount::of_len(self.matching),
            sprint: self.sprint.facet(),
            release: self.release.facet(),
            component: self.component.facet(),
            type_id: self.type_id.facet(),
            status: self.status.facet(),
            priority: self.priority.facet(),
            stage: self.stage.facet(),
            label: self.label.facet(),
            agent: self.agent.facet(),
        }
    }
}

/// The facets of `filters` on its list (the archive's with `archived`): a task every group keeps counts in each
/// group's facet, one that a single group doesn't keep in that group's only, one that two don't in none.
///
/// # Errors
/// As [`crate::query::list_matching`].
pub fn filter_facets(project: &Project, filters: &Filters) -> Result<FilterFacets> {
    let vocab = project.store().vocabulary()?;
    // The board's tasks, as the tasks route lists them (ATM-1242): those shown from linked working copies in place
    let copies = if filters.archived || project.collection() != atm_common::Collection::Tasks {
        Vec::new()
    } else {
        crate::worktrees::shown_copies(project)
    };
    let (candidates, groups) = candidates_among(project, filters, &copies)?;
    let mut counts = FacetCounts::new();
    for t in candidates {
        let mut misses = groups.misses(vocab, t);
        match (misses.next(), misses.next()) {
            (None, _) => {
                counts.matching += 1;
                for group in FilterGroup::ALL {
                    counts.add(group, vocab, &groups, t);
                }
            }
            (Some(group), None) => counts.add(group, vocab, &groups, t),
            (Some(_), Some(_)) => {}
        }
    }
    Ok(counts.facets())
}

/// A sprint's tasks in one list (`sprint` none: the backlog's).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintTally {
    pub sprint: Option<SprintId>,
    pub tasks: ListCount,
    /// Those still open in a sprint that closed (the scope bar's leftovers, T-323).
    pub open_in_closed: ListCount,
    pub kinds: KindCounts,
}

/// Tasks by the kind of their status; one whose status has no kind counts as to do, as the page counts it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct KindCounts {
    pub todo: ListCount,
    pub active: ListCount,
    pub review: ListCount,
    pub blocked: ListCount,
    pub done: ListCount,
    pub skipped: ListCount,
}

impl KindCounts {
    /// One more task, of `kind`.
    pub(crate) fn add(&mut self, kind: Option<Kind>) {
        let count = match kind.unwrap_or(Kind::Todo) {
            Kind::Todo => &mut self.todo,
            Kind::Active => &mut self.active,
            Kind::Review => &mut self.review,
            Kind::Blocked => &mut self.blocked,
            Kind::Done => &mut self.done,
            Kind::Skipped => &mut self.skipped,
        };
        *count = ListCount::new(count.get() + 1);
    }

    /// The counts a store kept by kind (ATM-1252), `without_kind` of them with a status of no kind, counted as to do.
    pub(crate) fn of_store(kinds: &atm_common::KindCounts, without_kind: ListCount) -> Self {
        let of = |kind| ListCount::of_len(kinds.of(kind));
        Self {
            todo: ListCount::new(of(Kind::Todo).get().saturating_add(without_kind.get())),
            active: of(Kind::Active),
            review: of(Kind::Review),
            blocked: of(Kind::Blocked),
            done: of(Kind::Done),
            skipped: of(Kind::Skipped),
        }
    }
}

/// The values a list's tasks have in each filter group, each once with how many tasks have it (ATM-1230: the project
/// tab's counts), sorted by name (the page orders them by the vocabulary): each task's effective release and priority,
/// its stage and who worked on it, as its view says them; a task with a label twice counts once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct FilterValues {
    pub release: Vec<ValueUse<ReleaseId>>,
    pub component: Vec<ValueUse<ComponentId>>,
    #[serde(rename = "type")]
    pub type_id: Vec<ValueUse<TypeId>>,
    pub status: Vec<ValueUse<StatusId>>,
    pub priority: Vec<ValueUse<PriorityId>>,
    pub label: Vec<ValueUse<Label>>,
    pub agent: Vec<ValueUse<Actor>>,
    pub stage: Vec<ValueUse<String>>,
}

/// A value and how many of a list's tasks have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ValueUse<T> {
    pub value: T,
    pub tasks: ListCount,
}

/// Each value's count, in the map's order.
fn uses<T>(counted: BTreeMap<T, usize>) -> Vec<ValueUse<T>> {
    counted
        .into_iter()
        .map(|(value, n)| ValueUse {
            value,
            tasks: ListCount::of_len(n),
        })
        .collect()
}

/// One more task with each of `values`, each counted once; how many values it had.
fn count<T: Ord>(counted: &mut BTreeMap<T, usize>, values: impl IntoIterator<Item = T>) -> usize {
    let once: BTreeSet<T> = values.into_iter().collect();
    let had = once.len();
    for value in once {
        *counted.entry(value).or_default() += 1;
    }
    had
}

/// The project's tasks tallied, the working ones and the archive's, each with the facets of `filters` (whose
/// `archived`, page and order are left out: each list is tallied whole).
///
/// # Errors
/// A filter naming no such sprint or release; task data that can't be read.
pub fn task_tallies(project: &Project, filters: &Filters) -> Result<TaskTallies> {
    let list = |archived: bool| -> Result<TaskTally> {
        let mut tally = tally(&task_views(
            project,
            &Filters {
                archived,
                ..Filters::default()
            },
        )?);
        tally.facets = filter_facets(
            project,
            &Filters {
                archived,
                page: TaskPage::default(),
                ..filters.clone()
            },
        )?;
        Ok(tally)
    };
    Ok(TaskTallies {
        working: list(false)?,
        archived: list(true)?,
    })
}

/// One list's views tallied.
#[must_use]
pub fn tally(views: &[TaskView]) -> TaskTally {
    let mut sprints: BTreeMap<Option<SprintId>, SprintTally> = BTreeMap::new();
    let mut release = BTreeMap::new();
    let mut component = BTreeMap::new();
    let mut type_id = BTreeMap::new();
    let mut status = BTreeMap::new();
    let mut priority = BTreeMap::new();
    let mut label = BTreeMap::new();
    let mut agent = BTreeMap::new();
    let mut stage = BTreeMap::new();
    let mut resolutions: Vec<ValueUse<TaskResolution>> = Vec::new();
    for view in views {
        let (task, derived) = (&view.task, &view.derived);
        let sprint = sprints
            .entry(derived.sprint.clone())
            .or_insert_with(|| SprintTally {
                sprint: derived.sprint.clone(),
                ..SprintTally::default()
            });
        sprint.tasks = ListCount::new(sprint.tasks.get() + 1);
        if derived.in_closed_sprint {
            sprint.open_in_closed = ListCount::new(sprint.open_in_closed.get() + 1);
        }
        sprint.kinds.add(derived.kind);
        count(&mut release, derived.effective_release.clone());
        count(&mut component, task.components().cloned());
        count(&mut type_id, task.task_type().cloned());
        count(&mut status, task.status().cloned());
        count(&mut priority, [derived.priority.clone()]);
        count(&mut label, task.labels().cloned());
        count(&mut agent, task.worked_by().cloned());
        count(&mut stage, derived.stage.map(str::to_string));
        if let Some(resolution) = derived.resolution {
            match resolutions.iter_mut().find(|u| u.value == resolution) {
                Some(found) => found.tasks = ListCount::new(found.tasks.get() + 1),
                None => resolutions.push(ValueUse {
                    value: resolution,
                    tasks: ListCount::new(1),
                }),
            }
        }
    }
    // The backlog (no sprint) sorts first in the map; it is listed last
    let mut sprints: Vec<SprintTally> = sprints.into_values().collect();
    if sprints.first().is_some_and(|s| s.sprint.is_none()) {
        sprints.rotate_left(1);
    }
    TaskTally {
        tasks: ListCount::of_len(views.len()),
        sprints,
        values: FilterValues {
            release: uses(release),
            component: uses(component),
            type_id: uses(type_id),
            status: uses(status),
            priority: uses(priority),
            label: uses(label),
            agent: uses(agent),
            stage: uses(stage),
        },
        resolutions,
        facets: FilterFacets::default(),
        first_created: views.iter().filter_map(|v| v.task.created_at()).min(),
        problems: ListCount::of_len(
            views
                .iter()
                .filter_map(|v| v.derived.problems.as_ref())
                .map(Vec::len)
                .sum(),
        ),
    }
}

#[cfg(test)]
mod tests;
