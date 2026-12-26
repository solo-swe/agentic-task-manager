use atm_common::Instant;
use atm_common::task_page::PageSize;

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
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page<T, P> {
    pub entries: Vec<T>,
    pub next: Option<P>,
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

    fn with(mut self, field: Field, test: FieldTest) -> Self {
        self.conditions.push(Condition { field, test });
        self
    }
}
