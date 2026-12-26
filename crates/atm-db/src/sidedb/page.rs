use atm_common::task_page::{ListCount, TaskOrder};
use atm_common::{Collection, Kind, KindCounts, Result, TaskId, Vocabulary};
use sidedb::{CountQuery, Database, Items, Order, Query, Scalar};

use super::{failed, schema};
use crate::page_query::{ElementFilter, TaskIdPage, TaskPageQuery};

pub(super) fn of_collection(collection: Collection) -> Query {
    let task = Query::kind(schema::TASK);
    match collection {
        Collection::Tasks => task.is_in(
            schema::COLLECTION,
            [Scalar::from(collection.name()), Scalar::Null],
        ),
        Collection::Inbox => task.eq(schema::COLLECTION, collection.name()),
    }
}

fn elements<T>(
    query: Query,
    field: &str,
    filter: &ElementFilter<T>,
    text: impl Fn(&T) -> &str,
) -> Query {
    if filter.is_open() {
        return query;
    }
    if filter.values.is_empty() {
        return query.empty(field);
    }
    let mut values: Vec<Scalar> = filter
        .values
        .iter()
        .map(|v| Scalar::from(text(v)))
        .collect();
    if filter.none {
        values.push(Scalar::Null);
    }
    query.is_in(field, values)
}

fn total_of(counted: &[sidedb::ValueCount]) -> ListCount {
    ListCount::of_len(
        counted
            .iter()
            .map(|c| usize::try_from(c.count).unwrap_or(usize::MAX))
            .fold(0, usize::saturating_add),
    )
}

fn kinds_of(counted: &[sidedb::ValueCount]) -> (KindCounts, ListCount) {
    let mut kinds = KindCounts::default();
    let mut without = 0;
    for c in counted {
        let count = usize::try_from(c.count).unwrap_or(usize::MAX);
        let kind = match &c.value {
            Some(Scalar::String(name)) => Kind::ALL.into_iter().find(|k| k.as_str() == name),
            _ => None,
        };
        match kind {
            Some(kind) => kinds.add_count(kind, count),
            None => without += count,
        }
    }
    (kinds, ListCount::of_len(without))
}

pub(super) fn task_ids(items: &[sidedb::Item]) -> Vec<TaskId> {
    items
        .iter()
        .filter_map(|item| match item.field("id")? {
            sidedb::Value::Scalar(Scalar::String(id)) => TaskId::parse(id).ok(),
            _ => None,
        })
        .collect()
}

pub(super) fn task_page(
    db: &impl Database,
    vocabulary: &Vocabulary,
    query: &TaskPageQuery,
) -> Option<Result<TaskIdPage>> {
    let keys = match query.page.order {
        Some(order) => Some(schema::order_keys(order)?),
        None => None,
    };
    let base = of_collection(query.collection);
    let answered = (|| -> Result<Option<TaskIdPage>> {
        let checking = atm_common::timings::phase("sidedb page: exact");
        if !exact(db, &base, vocabulary, query)? {
            return Ok(None);
        }
        drop(checking);
        let _counting = atm_common::timings::phase("sidedb page: counted, listed");
        let Some(q) = filtered(base, vocabulary, query) else {
            return Ok(Some(TaskIdPage {
                ids: Vec::new(),
                total: ListCount::default(),
                kinds: KindCounts::default(),
                without_kind: ListCount::default(),
            }));
        };
        let counted = db
            .items()
            .count_by(&CountQuery::new(q.clone(), schema::STATUS_KIND))
            .map_err(|e| failed(&e))?;
        let total = total_of(&counted.entries);
        let (kinds, without_kind) = kinds_of(&counted.entries);
        let ordered = match keys {
            Some(keys) => q.order(Order::by(keys)),
            None => q,
        };
        Ok(Some(TaskIdPage {
            ids: page_ids(db, &ordered, query)?,
            total,
            kinds,
            without_kind,
        }))
    })();
    answered.transpose()
}

fn exact(
    db: &impl Database,
    base: &Query,
    vocabulary: &Vocabulary,
    query: &TaskPageQuery,
) -> Result<bool> {
    let count = |q: &Query| db.items().count(q).map_err(|e| failed(&e));
    let ranked = !query.priorities.is_empty()
        || matches!(
            query.page.order,
            Some(TaskOrder::Priority | TaskOrder::ReadyFirst)
        );
    if ranked && count(&base.clone().empty(schema::RANK))? > 0 {
        return Ok(false);
    }
    let reads_readiness =
        query.ready || query.blocked || query.page.order == Some(TaskOrder::ReadyFirst);
    if reads_readiness && count(&base.clone().eq(schema::READY_UNSURE_FIELD, true))? > 0 {
        return Ok(false);
    }
    if query.sprints.is_some() {
        if vocabulary.sprints.is_empty() {
            return Ok(false);
        }
        let known: Vec<Scalar> = vocabulary
            .sprints
            .iter()
            .map(|s| Scalar::from(s.id().as_str()))
            .chain([Scalar::Null])
            .collect();
        if count(&base.clone().is_in("sprint", known))? != count(base)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn filtered(base: Query, vocabulary: &Vocabulary, query: &TaskPageQuery) -> Option<Query> {
    let mut q = base;
    if let Some(sprints) = &query.sprints {
        let mut values: Vec<Scalar> = sprints
            .sprints
            .iter()
            .map(|s| Scalar::from(s.as_str()))
            .collect();
        if sprints.backlog {
            values.push(Scalar::Null);
        }
        q = q.is_in("sprint", values);
    }
    if !query.statuses.is_empty() {
        q = q.is_in(
            schema::STATUS_ID,
            query.statuses.iter().map(|s| Scalar::from(s.as_str())),
        );
    }
    if !query.types.is_empty() {
        q = q.is_in("type", query.types.iter().map(|t| Scalar::from(t.as_str())));
    }
    if !query.priorities.is_empty() {
        let ranks: Vec<Scalar> = query
            .priorities
            .iter()
            .filter(|p| vocabulary.priorities.iter().any(|t| t.id == **p))
            .map(|p| {
                Scalar::Int(i64::try_from(vocabulary.priority_rank(Some(p))).unwrap_or(i64::MAX))
            })
            .collect();
        if ranks.is_empty() {
            return None;
        }
        q = q.is_in(schema::RANK, ranks);
    }
    q = elements(q, "labels", &query.labels, atm_common::Label::as_str);
    q = elements(
        q,
        "components",
        &query.components,
        atm_common::ComponentId::as_str,
    );
    if query.ready {
        q = q.eq(schema::READY_FIELD, true);
    }
    if query.blocked {
        q = q.eq("blocked", true);
    }
    if let Some(only) = &query.only {
        q = q.is_in("id", only.iter().map(|id| Scalar::from(id.as_str())));
    }
    Some(q)
}

fn page_ids(db: &impl Database, ordered: &Query, query: &TaskPageQuery) -> Result<Vec<TaskId>> {
    Ok(task_ids(&page_items(db, ordered, query)?))
}

fn page_items(
    db: &impl Database,
    ordered: &Query,
    query: &TaskPageQuery,
) -> Result<Vec<sidedb::Item>> {
    let size = query.page.size.map(atm_common::task_page::PageSize::get);
    if size == Some(0) {
        return Ok(Vec::new());
    }
    let start = query.page.start.get();
    let from = if start == 0 {
        ordered.clone()
    } else {
        let before = db
            .items()
            .ids(&ordered.clone().limit(start))
            .map_err(|e| failed(&e))?;
        match before.next {
            Some(position) => ordered.clone().after(position),
            None => return Ok(Vec::new()),
        }
    };
    if let Some(size) = size {
        return Ok(db
            .items()
            .list(&from.limit(size))
            .map_err(|e| failed(&e))?
            .entries);
    }
    let mut items = Vec::new();
    let mut next = from.clone().limit(super::FULL_SCAN_PAGE);
    loop {
        let page = db.items().list(&next).map_err(|e| failed(&e))?;
        items.extend(page.entries);
        match page.next {
            Some(position) => next = from.clone().after(position).limit(super::FULL_SCAN_PAGE),
            None => return Ok(items),
        }
    }
}
