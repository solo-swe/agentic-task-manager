//! A page of tasks asked of a store's index (ATM-1252): the filters an index can answer, an order and a page, and the
//! page's tasks with how many the filters keep. A store without such an index answers none ([`crate::Store::task_page`]),
//! and atm-lib pages the tasks in memory.

use atm_common::task_page::{ListCount, TaskPage};
use atm_common::{
    Collection, ComponentId, KindCounts, Label, PriorityId, SprintId, StatusId, TaskId, TypeId,
};

/// A group of a list field's values (labels, components): a task with any of them is kept, and one with none when
/// `none` is set (atm-lib's *No label*); every task when neither is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementFilter<T> {
    pub values: Vec<T>,
    pub none: bool,
}

impl<T> Default for ElementFilter<T> {
    fn default() -> Self {
        Self {
            values: Vec::new(),
            none: false,
        }
    }
}

impl<T> ElementFilter<T> {
    /// Whether it keeps every task.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.values.is_empty() && !self.none
    }
}

/// The sprints a task is kept in: one of `sprints` (the project's own, as it names them), or none with `backlog`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintFilter {
    pub sprints: Vec<SprintId>,
    pub backlog: bool,
}

/// What a page of one collection's tasks keeps: a task is kept when every filter given keeps it, and a filter keeps a
/// task with any of its values. Its effective priority (its own, else the default) is the one filtered by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskPageQuery {
    pub collection: Collection,
    pub statuses: Vec<StatusId>,
    pub types: Vec<TypeId>,
    pub priorities: Vec<PriorityId>,
    pub labels: ElementFilter<Label>,
    pub components: ElementFilter<ComponentId>,
    /// None: every sprint and none
    pub sprints: Option<SprintFilter>,
    /// Only to-do tasks whose dependencies are done
    pub ready: bool,
    /// Only blocked tasks and to-do tasks still waiting
    pub blocked: bool,
    /// Only these tasks (those named, those a search found): none, every task
    pub only: Option<Vec<TaskId>>,
    /// The order, where it starts and how many
    pub page: TaskPage,
}

impl TaskPageQuery {
    /// Every task of `collection`, as the store keeps them.
    #[must_use]
    pub fn of(collection: Collection) -> Self {
        Self {
            collection,
            statuses: Vec::new(),
            types: Vec::new(),
            priorities: Vec::new(),
            labels: ElementFilter::default(),
            components: ElementFilter::default(),
            sprints: None,
            ready: false,
            blocked: false,
            only: None,
            page: TaskPage::default(),
        }
    }
}

/// A store's answer: the page's tasks in their order, how many the filters keep, and those by the kind of their status,
/// a task whose status has no kind apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskIdPage {
    pub ids: Vec<TaskId>,
    pub total: ListCount,
    pub kinds: KindCounts,
    pub without_kind: ListCount,
}
