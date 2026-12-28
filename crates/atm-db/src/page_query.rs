use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{
    Collection, ComponentId, Kind, KindCounts, Label, PriorityId, Result, SprintId, StatusId, Task,
    TaskId, TypeId, Vocabulary,
};

use crate::interface::Dao;
use crate::record_query::{
    BLOCKED, Direction, Field, FieldValue, KIND, NUMBER, OrderKey, Query, RANK, READY, READY_UNSURE,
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

const SPRINT: Field = Field::named("sprint");
const COLLECTION: Field = Field::named("collection");

/// The condition on a task's collection: a task with none is one of the project's tasks.
#[must_use]
pub fn of_collection(query: Query, collection: Collection) -> Query {
    let named = vec![FieldValue::Text(collection.name().to_owned())];
    match collection {
        Collection::Tasks => query.one_of_or_empty(COLLECTION, named),
        Collection::Inbox => query.one_of(COLLECTION, named),
    }
}

/// The page `query` asks for, from the tasks `dao` lists and counts, `vocabulary` the collection's: none when the store
/// can't answer it exactly as atm-lib would in memory (a task whose readiness is the rules' to judge while the page reads
/// readiness, one without a rank while it reads priorities, one in a sprint the project doesn't have while it filters
/// by sprint, one without a number while it is ordered, or the phase order).
///
/// # Errors
/// When the store can't be read.
pub fn task_page<D: Dao<Task>>(
    dao: &D,
    vocabulary: &Vocabulary,
    query: &TaskPageQuery,
) -> Result<Option<TaskIdPage>> {
    let keys = match query.page.order {
        Some(order) => match order_keys(order) {
            Some(keys) => keys,
            None => return Ok(None),
        },
        None => Vec::new(),
    };
    let base = of_collection(Query::new(), query.collection);
    if !exact(dao, &base, vocabulary, query)? {
        return Ok(None);
    }
    let Some(filtered) = filtered(base, vocabulary, query) else {
        return Ok(Some(TaskIdPage {
            ids: Vec::new(),
            total: ListCount::default(),
            kinds: KindCounts::default(),
            without_kind: ListCount::default(),
        }));
    };
    let counted = dao.count(&filtered, Some(KIND))?;
    let mut kinds = KindCounts::default();
    for (value, count) in counted.values() {
        let kind = match value {
            FieldValue::Text(name) => Kind::ALL.into_iter().find(|k| k.as_str() == name),
            _ => None,
        };
        if let Some(kind) = kind {
            kinds.add_count(kind, usize::try_from(count.get()).unwrap_or(usize::MAX));
        }
    }
    let total = counted.total();
    let without_kind = ListCount::of_len(
        usize::try_from(total.get())
            .unwrap_or(usize::MAX)
            .saturating_sub(kinds.total()),
    );
    let ordered = keys
        .into_iter()
        .fold(filtered, |q, key| q.order_by(key.field, key.direction));
    Ok(Some(TaskIdPage {
        ids: page_ids(dao, &ordered, &query.page)?,
        total,
        kinds,
        without_kind,
    }))
}

/// The keys a page in `order` is listed by, each ending in the task's number, as atm's ties keep the order tasks were
/// added in; none for an unmigrated project's phase order, which atm-lib orders in memory. A time is atm's text,
/// `YYYY-MM-DDTHH:MM:SSZ`, which sorts as the times do.
#[must_use]
pub fn order_keys(order: TaskOrder) -> Option<Vec<OrderKey>> {
    use Direction::{Ascending, Descending};
    let key = |field, direction| OrderKey { field, direction };
    let latest =
        |field: &'static str| vec![key(Field::named(field), Descending), key(NUMBER, Ascending)];
    Some(match order {
        TaskOrder::Key => vec![key(NUMBER, Ascending)],
        TaskOrder::Priority => vec![key(RANK, Ascending), key(NUMBER, Ascending)],
        TaskOrder::ReadyFirst => vec![
            key(READY, Descending),
            key(RANK, Ascending),
            key(NUMBER, Ascending),
        ],
        TaskOrder::RecentlyStarted => latest("started_at"),
        TaskOrder::RecentlyCompleted => latest("completed_at"),
        TaskOrder::RecentlyUpdated => latest("updated_at"),
        TaskOrder::RecentlyCreated => latest("created_at"),
        TaskOrder::Phase => return None,
    })
}

fn exact<D: Dao<Task>>(
    dao: &D,
    base: &Query,
    vocabulary: &Vocabulary,
    query: &TaskPageQuery,
) -> Result<bool> {
    let count = |q: Query| -> Result<u32> { Ok(dao.count(&q, None)?.total().get()) };
    if query.page.order.is_some() && count(base.clone().empty(NUMBER))? > 0 {
        return Ok(false);
    }
    let ranked = !query.priorities.is_empty()
        || matches!(
            query.page.order,
            Some(TaskOrder::Priority | TaskOrder::ReadyFirst)
        );
    if ranked && count(base.clone().empty(RANK))? > 0 {
        return Ok(false);
    }
    let reads_readiness =
        query.ready || query.blocked || query.page.order == Some(TaskOrder::ReadyFirst);
    if reads_readiness && count(base.clone().eq(READY_UNSURE, FieldValue::Flag(true)))? > 0 {
        return Ok(false);
    }
    if query.sprints.is_some() {
        if vocabulary.sprints.is_empty() {
            return Ok(false);
        }
        let known = vocabulary
            .sprints
            .iter()
            .map(|s| FieldValue::Text(s.id().as_str().to_owned()))
            .collect();
        if count(base.clone().one_of_or_empty(SPRINT, known))? != count(base.clone())? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn texts<T>(values: &[T], text: impl Fn(&T) -> &str) -> Vec<FieldValue> {
    values
        .iter()
        .map(|v| FieldValue::Text(text(v).to_owned()))
        .collect()
}

fn elements<T>(
    query: Query,
    field: Field,
    filter: &ElementFilter<T>,
    text: impl Fn(&T) -> &str,
) -> Query {
    if filter.is_open() {
        return query;
    }
    let values = texts(&filter.values, text);
    if filter.none {
        query.one_of_or_empty(field, values)
    } else {
        query.one_of(field, values)
    }
}

fn filtered(base: Query, vocabulary: &Vocabulary, query: &TaskPageQuery) -> Option<Query> {
    let mut q = base;
    if let Some(sprints) = &query.sprints {
        let named = texts(&sprints.sprints, SprintId::as_str);
        q = if sprints.backlog {
            q.one_of_or_empty(SPRINT, named)
        } else {
            q.one_of(SPRINT, named)
        };
    }
    if !query.statuses.is_empty() {
        q = q.one_of(
            Field::named("status"),
            texts(&query.statuses, StatusId::as_str),
        );
    }
    if !query.types.is_empty() {
        q = q.one_of(Field::named("type"), texts(&query.types, TypeId::as_str));
    }
    if !query.priorities.is_empty() {
        let ranks: Vec<FieldValue> = query
            .priorities
            .iter()
            .filter(|p| vocabulary.priorities.iter().any(|t| t.id == **p))
            .map(|p| {
                FieldValue::Number(
                    i64::try_from(vocabulary.priority_rank(Some(p))).unwrap_or(i64::MAX),
                )
            })
            .collect();
        if ranks.is_empty() {
            return None;
        }
        q = q.one_of(RANK, ranks);
    }
    q = elements(q, Field::named("labels"), &query.labels, Label::as_str);
    q = elements(
        q,
        Field::named("components"),
        &query.components,
        ComponentId::as_str,
    );
    if query.ready {
        q = q.eq(READY, FieldValue::Flag(true));
    }
    if query.blocked {
        q = q.eq(BLOCKED, FieldValue::Flag(true));
    }
    if let Some(only) = &query.only {
        q = q.one_of(Field::named("id"), texts(only, TaskId::as_str));
    }
    Some(q)
}

fn page_ids<D: Dao<Task>>(dao: &D, ordered: &Query, page: &TaskPage) -> Result<Vec<TaskId>> {
    if page.size.is_some_and(|size| size.get() == 0) {
        return Ok(Vec::new());
    }
    let mut after = None;
    let mut skipped = 0;
    while skipped < page.start.get() {
        let step = (page.start.get() - skipped).min(PageSize::MAX);
        let passed = dao.list(&ordered.clone().limit(PageSize::new(step)?), after.as_ref())?;
        skipped += step;
        match passed.next {
            Some(next) => after = Some(next),
            None => return Ok(Vec::new()),
        }
    }
    let mut ids = Vec::new();
    loop {
        let left = page
            .size
            .map(|size| size.get() - u32::try_from(ids.len()).unwrap_or(u32::MAX));
        let step = left.map_or(PageSize::MAX, |left| left.min(PageSize::MAX));
        let listed = dao.list(&ordered.clone().limit(PageSize::new(step)?), after.as_ref())?;
        ids.extend(listed.entries.iter().filter_map(|t| t.id().cloned()));
        let full = page
            .size
            .is_some_and(|size| u32::try_from(ids.len()).unwrap_or(u32::MAX) >= size.get());
        match listed.next {
            Some(next) if !full => after = Some(next),
            _ => return Ok(ids),
        }
    }
}
