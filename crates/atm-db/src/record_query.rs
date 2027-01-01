use atm_common::search::SearchText;
use atm_common::task_page::{ListCount, PageSize};
use atm_common::{ChangeCursor, Instant, Result, Task};

use crate::change_set::TaskPlace;

/// A task's place, working or archived: a task lists as working unless a query asks for another place.
pub const PLACE: Field = Field::named("place");

/// Whether a task is ready, as the store can tell: to do, and every task it depends on that the store holds is done.
/// One it doesn't hold (another project's, a missing one) is the rules' to judge.
pub const READY: Field = Field::named("ready");

/// Whether a to-do task's readiness is the rules' to judge, not [`READY`]'s: it depends on a task the store doesn't
/// hold, or on a skipped one.
pub const READY_UNSURE: Field = Field::named("ready_unsure");

/// The kind of a task's status (`todo`, `active`, …), from the project's statuses: none for a status it doesn't have.
pub const KIND: Field = Field::named("status_kind");

/// Whether a task is blocked: its status is of the blocked kind, or it is to do and waits on a task the store holds.
pub const BLOCKED: Field = Field::named("blocked");

/// A task's priority's place among the project's priorities, the default's for none: what a priority filter and order
/// read.
pub const RANK: Field = Field::named("rank");

/// A task's number, its key's.
pub const NUMBER: Field = Field::named("number");

/// How many records a query matches, and, counted by a field, how many hold each of its values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldCounts {
    total: ListCount,
    values: Vec<(FieldValue, ListCount)>,
}

impl FieldCounts {
    /// `total` records, counted by no field.
    #[must_use]
    pub fn of_total(total: ListCount) -> Self {
        Self {
            total,
            values: Vec::new(),
        }
    }

    /// `total` records, of which those holding each value are `values`: one with none (or a value no other kind of
    /// value) is in the total only.
    #[must_use]
    pub fn of_values(total: ListCount, values: Vec<(FieldValue, ListCount)>) -> Self {
        Self { total, values }
    }

    #[must_use]
    pub fn total(&self) -> ListCount {
        self.total
    }

    /// How many hold `value`.
    #[must_use]
    pub fn of(&self, value: &FieldValue) -> ListCount {
        self.values
            .iter()
            .find(|(held, _)| held == value)
            .map_or_else(ListCount::default, |(_, count)| *count)
    }

    /// Each value held, with how many hold it.
    pub fn values(&self) -> impl Iterator<Item = &(FieldValue, ListCount)> {
        self.values.iter()
    }
}

/// A field of a kind of record, as a query names it: each record type says which fields it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Field(&'static str);

impl Field {
    /// The field named `name`.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self(name)
    }

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }
}

/// A value a field is compared with.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Text(String),
    Number(i64),
    Flag(bool),
    Time(Instant),
}

/// What a condition asks of a field: a list field passes when one of its elements does.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldTest {
    Equals(FieldValue),
    OneOf(Vec<FieldValue>),
    Empty,
    /// One of the values, or nothing in the field ([`FieldTest::Empty`]'s): a task in these sprints or in none.
    OneOfOrEmpty(Vec<FieldValue>),
}

/// One condition of a query: `field` passes `test`.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub field: Field,
    pub test: FieldTest,
}

/// Which way an order runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

/// One key of an order: `field`, running `direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderKey {
    pub field: Field,
    pub direction: Direction,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Query {
    pub conditions: Vec<Condition>,
    pub order: Vec<OrderKey>,
    pub limit: Option<PageSize>,
    /// Only tasks whose searched fields match it, best match first where the store keeps a full-text index (in its own
    /// order otherwise): a search is of tasks alone, one page with no other order.
    pub text: Option<SearchText>,
    /// Whether deleted tasks are listed too (ADR-022 §3): left out of every read but what carries records whole, a
    /// conversion.
    pub deleted: DeletedTasks,
}

/// Whether a list of tasks holds the deleted ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeletedTasks {
    #[default]
    LeftOut,
    Listed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page<T, P> {
    pub entries: Vec<T>,
    pub next: Option<P>,
}

/// What happened to one record since a cursor.
#[derive(Debug, Clone, PartialEq)]
pub enum Change<T, Id> {
    /// It is kept, as it is now: made or changed.
    Kept(T),
    /// It is kept no more.
    Removed(Id),
    /// The store can't say what changed: read again.
    Reset,
}

/// What changed since a cursor, in the order it happened, and the cursor to ask from next.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeBatch<T, Id> {
    pub changes: Vec<Change<T, Id>>,
    pub cursor: ChangeCursor,
}

impl<T, Id> ChangeBatch<T, Id> {
    /// What a store that keeps no record of single changes says: read again when its data moved past `since`, to
    /// `now`, and nothing when it didn't.
    #[must_use]
    pub fn of_whole_data(since: &ChangeCursor, now: ChangeCursor) -> Self {
        let changes = if *since == now {
            Vec::new()
        } else {
            vec![Change::Reset]
        };
        Self {
            changes,
            cursor: now,
        }
    }
}

impl Query {
    /// Every record, in the order the store keeps them.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Only records whose `field` equals `value`.
    #[must_use]
    pub fn eq(self, field: Field, value: FieldValue) -> Self {
        self.with(field, FieldTest::Equals(value))
    }

    /// Only records whose `field` is one of `values`.
    #[must_use]
    pub fn one_of(self, field: Field, values: Vec<FieldValue>) -> Self {
        self.with(field, FieldTest::OneOf(values))
    }

    /// Only records with no `field`.
    #[must_use]
    pub fn empty(self, field: Field) -> Self {
        self.with(field, FieldTest::Empty)
    }

    /// Only records whose `field` is one of `values`, or holds nothing.
    #[must_use]
    pub fn one_of_or_empty(self, field: Field, values: Vec<FieldValue>) -> Self {
        self.with(field, FieldTest::OneOfOrEmpty(values))
    }

    /// Ordered by `field` too, running `direction`, after the keys given before.
    #[must_use]
    pub fn order_by(mut self, field: Field, direction: Direction) -> Self {
        self.order.push(OrderKey { field, direction });
        self
    }

    #[must_use]
    pub fn limit(mut self, limit: PageSize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// The deleted tasks too, each with its deletion.
    #[must_use]
    pub fn with_deleted(mut self) -> Self {
        self.deleted = DeletedTasks::Listed;
        self
    }

    /// Only tasks whose searched fields match `text` ([`SearchText::finds`]).
    #[must_use]
    pub fn matching(mut self, text: SearchText) -> Self {
        self.text = Some(text);
        self
    }

    /// Whether `task` matches its text, as a store that keeps no full-text index finds it; every task without one.
    #[must_use]
    pub fn finds(&self, task: &Task) -> bool {
        self.text.as_ref().is_none_or(|text| text.finds(task))
    }

    /// The same query with no text.
    #[must_use]
    pub fn without_text(&self) -> Self {
        Self {
            text: None,
            ..self.clone()
        }
    }

    /// Its text, when it has one: refused with an order or a page after the first, as a search is one page, best match
    /// first.
    ///
    /// # Errors
    /// `Invalid` for a text with an order, or with `after`.
    pub fn search<P>(&self, after: Option<&P>) -> Result<Option<&SearchText>> {
        let Some(text) = &self.text else {
            return Ok(None);
        };
        if !self.order.is_empty() || after.is_some() {
            return Err(atm_common::Error::Invalid(
                "a search is one page, best match first: no order or later page".into(),
            ));
        }
        Ok(Some(text))
    }

    /// Refused when it has a text: only the task DAO searches.
    ///
    /// # Errors
    /// `Invalid` for a query with a text.
    pub fn of_no_text(&self) -> Result<&Self> {
        match self.text {
            Some(_) => Err(atm_common::Error::Invalid(
                "only tasks are searched by their text".into(),
            )),
            None => Ok(self),
        }
    }

    /// Only tasks in one of `places`.
    #[must_use]
    pub fn in_places(self, places: &[TaskPlace]) -> Self {
        let named = places
            .iter()
            .map(|place| FieldValue::Text(place.name().to_owned()))
            .collect();
        self.one_of(PLACE, named)
    }

    pub(crate) fn asks_place(&self, place: TaskPlace) -> bool {
        let named = FieldValue::Text(place.name().to_owned());
        let mut tests = self
            .conditions
            .iter()
            .filter(|condition| condition.field == PLACE)
            .map(|condition| &condition.test)
            .peekable();
        if tests.peek().is_none() {
            return place == TaskPlace::Working;
        }
        tests.all(|test| match test {
            FieldTest::Equals(value) => *value == named,
            FieldTest::OneOf(values) | FieldTest::OneOfOrEmpty(values) => values.contains(&named),
            FieldTest::Empty => false,
        })
    }

    pub(crate) fn without_place(&self) -> Self {
        Self {
            conditions: self
                .conditions
                .iter()
                .filter(|condition| condition.field != PLACE)
                .cloned()
                .collect(),
            ..self.clone()
        }
    }

    fn with(mut self, field: Field, test: FieldTest) -> Self {
        self.conditions.push(Condition { field, test });
        self
    }
}
