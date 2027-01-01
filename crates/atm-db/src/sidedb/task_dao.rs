use std::collections::{HashMap, HashSet};

use atm_common::merge_rule::resolve;
use atm_common::search::SearchText;
use atm_common::task_page::{ListCount, PageSize};
use atm_common::{ChangeCursor, ClockedRecord, Error, Result, Task, TaskId};
use sidedb::{Database, Order, Position, Scalar, SearchQuery, SortKey};

use super::changes::changes_of;
use super::{FULL_SCAN_PAGE, failed, lazy, page, schema, updates};
use crate::change_set::{ChangeSet, TaskPlace};
use crate::interface::Dao;
use crate::record_query::{
    ChangeBatch, DeletedTasks, Direction, Field, FieldCounts, FieldTest, FieldValue, Page, Query,
};

pub struct SidedbTaskDao<'a> {
    db: &'a Database,
}

impl<'a> SidedbTaskDao<'a> {
    /// The tasks of `db`.
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    fn held(&self, id: &TaskId) -> Result<Task> {
        self.read(id)?
            .ok_or_else(|| Error::NotFound(format!("no task {id}")))
    }

    fn written(&self, changes: &ChangeSet, id: &TaskId) -> Result<Task> {
        updates::write(self.db, changes)?;
        self.kept(id)?
            .ok_or_else(|| Error::NotFound(format!("no task {id}")))
    }

    fn kept(&self, id: &TaskId) -> Result<Option<Task>> {
        let asked = sidedb::Query::kind(schema::TASK).eq("id", id.as_str());
        Ok(lazy::stored_tasks(self.db, &asked)?
            .first()
            .and_then(lazy::task_from_stored))
    }

    fn ranked_ids(&self, text: &SearchText) -> Result<Vec<TaskId>> {
        let tasks = || {
            SearchQuery::new(text.as_str())
                .kind(schema::TASK)
                .limit(FULL_SCAN_PAGE)
        };
        let mut query = tasks();
        let mut met = HashSet::new();
        let mut ids = Vec::new();
        loop {
            let page = self.db.items().search(&query).map_err(|e| failed(&e))?;
            for id in page::task_ids(&page.entries) {
                if met.insert(id.clone()) {
                    ids.push(id);
                }
            }
            match page.next {
                Some(next) => query = tasks().after(next),
                None => return Ok(ids),
            }
        }
    }

    fn searched(&self, query: &Query, text: &SearchText) -> Result<Vec<Task>> {
        let ranked = self.ranked_ids(text)?;
        let rest = query.without_text();
        let mut held: HashMap<TaskId, Task> = HashMap::new();
        for batch in ranked.chunks(lazy::IDS_PER_QUERY) {
            let asked = with_conditions(
                live_tasks().is_in("id", batch.iter().map(|id| Scalar::from(id.as_str()))),
                &rest,
            );
            for task in lazy::tasks_from_stored(&lazy::stored_tasks(self.db, &asked)?) {
                if let Some(id) = task.id().cloned() {
                    held.insert(id, task);
                }
            }
        }
        let mut found: Vec<Task> = ranked.iter().filter_map(|id| held.remove(id)).collect();
        if let Some(limit) = query.limit {
            found.truncate(usize::try_from(limit.get()).unwrap_or(usize::MAX));
        }
        Ok(found)
    }
}

fn scalar(value: &FieldValue) -> Scalar {
    match value {
        FieldValue::Text(text) => Scalar::from(text.as_str()),
        FieldValue::Number(n) => Scalar::Int(*n),
        FieldValue::Flag(flag) => Scalar::Bool(*flag),
        FieldValue::Time(at) => Scalar::from(at.to_string()),
    }
}

fn stored_field(name: &'static str) -> &'static str {
    if name == schema::TASK_STATUS {
        schema::STATUS_ID
    } else {
        name
    }
}

pub(super) fn with_conditions(mut asked: sidedb::Query, query: &Query) -> sidedb::Query {
    for condition in &query.conditions {
        let field = stored_field(condition.field.name());
        asked = match &condition.test {
            FieldTest::Equals(value) => asked.eq(field, scalar(value)),
            FieldTest::OneOf(values) => asked.is_in(field, values.iter().map(scalar)),
            FieldTest::Empty => asked.empty(field),
            FieldTest::OneOfOrEmpty(values) => {
                asked.is_in(field, values.iter().map(scalar).chain([Scalar::Null]))
            }
        };
    }
    asked
}

fn order_of(query: &Query) -> Order {
    Order::by(query.order.iter().map(|key| match key.direction {
        Direction::Ascending => SortKey::ascending(stored_field(key.field.name())),
        Direction::Descending => SortKey::descending(stored_field(key.field.name())),
    }))
}

fn live_tasks() -> sidedb::Query {
    sidedb::Query::kind(schema::TASK).is_in(schema::DELETED, [Scalar::Null])
}

fn tasks_listed(query: &Query) -> sidedb::Query {
    match query.deleted {
        DeletedTasks::LeftOut => live_tasks(),
        DeletedTasks::Listed => sidedb::Query::kind(schema::TASK),
    }
}

fn sidedb_query(query: &Query) -> sidedb::Query {
    let asked = with_conditions(tasks_listed(query), query);
    if query.order.is_empty() {
        return asked;
    }
    asked.order(order_of(query))
}

impl Dao<Task> for SidedbTaskDao<'_> {
    type Id = TaskId;
    type Position = Position;

    fn create(&mut self, record: &Task) -> Result<Task> {
        let mut task = record.clone();
        let id = task.id().cloned().unwrap_or_else(TaskId::new_uuid);
        task.set_id(&id);
        let mut changes = ChangeSet::default();
        match self.kept(&id)? {
            Some(kept) if !kept.is_deleted() => {
                return Err(Error::Conflict(format!("a task {id} is kept already")));
            }
            Some(deleted) => changes.update(deleted.clone(), resolve(&deleted, &task)),
            None => changes.create(task),
        }
        self.written(&changes, &id)
    }

    fn read(&self, id: &TaskId) -> Result<Option<Task>> {
        let asked = live_tasks().eq("id", id.as_str());
        let stored = lazy::stored_tasks(self.db, &asked)?;
        Ok(stored.first().and_then(lazy::task_from_stored))
    }

    fn update(&mut self, record: &Task) -> Result<Task> {
        let id = record
            .id()
            .ok_or_else(|| Error::Invalid("a task without an ID can't be updated".into()))?
            .clone();
        let mut changes = ChangeSet::default();
        changes.update(self.held(&id)?, record.clone());
        self.written(&changes, &id)
    }

    fn delete(&mut self, id: &TaskId) -> Result<()> {
        let mut changes = ChangeSet::default();
        changes.remove(TaskPlace::Working, self.held(id)?, None);
        updates::write(self.db, &changes)
    }

    fn list(&self, query: &Query, after: Option<&Position>) -> Result<Page<Task, Position>> {
        if !query.asks_place(TaskPlace::Working) {
            return Ok(Page {
                entries: Vec::new(),
                next: None,
            });
        }
        let query = query.without_place();
        if let Some(text) = query.search(after)? {
            return Ok(Page {
                entries: self.searched(&query, text)?,
                next: None,
            });
        }
        let mut asked =
            sidedb_query(&query).limit(query.limit.map_or(FULL_SCAN_PAGE, PageSize::get));
        if let Some(position) = after {
            asked = asked.after(position.clone());
        }
        let _every = (query.conditions.is_empty() && query.limit.is_none())
            .then(|| atm_common::timings::phase(atm_common::timings::EVERY_ITEM_READ));
        let page = self.db.items().list(&asked).map_err(|e| failed(&e))?;
        Ok(Page {
            entries: lazy::tasks_from_stored(&page.entries),
            next: page.next,
        })
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        if !query.asks_place(TaskPlace::Working) {
            return Ok(FieldCounts::default());
        }
        if let Some(text) = query.search::<Position>(None)? {
            if by.is_some() {
                return Err(Error::Invalid(
                    "a search is counted whole, not by a field".into(),
                ));
            }
            let found = self.searched(&query.without_place(), text)?;
            return Ok(FieldCounts::of_total(ListCount::of_len(found.len())));
        }
        let asked = with_conditions(tasks_listed(query), &query.without_place());
        let total = ListCount::of_len(self.db.items().count(&asked).map_err(|e| failed(&e))?);
        let Some(by) = by else {
            return Ok(FieldCounts::of_total(total));
        };
        let counted = self
            .db
            .items()
            .count_by(&sidedb::CountQuery::new(asked, stored_field(by.name())))
            .map_err(|e| failed(&e))?;
        let values = counted
            .entries
            .iter()
            .filter_map(|c| {
                let value = match c.value.as_ref()? {
                    Scalar::String(text) => FieldValue::Text(text.clone()),
                    Scalar::Int(n) => FieldValue::Number(*n),
                    Scalar::Bool(flag) => FieldValue::Flag(*flag),
                    _ => return None,
                };
                Some((
                    value,
                    ListCount::of_len(usize::try_from(c.count).unwrap_or(usize::MAX)),
                ))
            })
            .collect();
        Ok(FieldCounts::of_values(total, values))
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Task, TaskId>> {
        changes_of(
            self.db,
            &[schema::TASK],
            since,
            lazy::task_from_stored,
            |task| task.id().cloned(),
        )
    }
}
