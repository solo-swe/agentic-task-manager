//! Which part of a list of tasks is read (ATM-1220): its order, where the page starts and how many it holds, so the
//! dashboard loads only what it shows. The list's total, before the page is cut, comes with it.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Task, TaskId, Vocabulary};

/// The order a list of tasks is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum TaskOrder {
    /// By number, lowest first: the order tasks were added in.
    Key,
    /// The last updated first.
    RecentlyUpdated,
    /// The last created first.
    RecentlyCreated,
    /// The most urgent (effective) priority first, then by number (ATM-1237: the List's priority sort).
    Priority,
    /// The ready tasks first, then by priority and number (the board's To Do column).
    ReadyFirst,
    /// The last started first (the board's In progress column).
    RecentlyStarted,
    /// The last completed first (the board's Done column).
    RecentlyCompleted,
}

/// Every order, as a query names it.
const ORDER_NAMES: [(&str, TaskOrder); 7] = [
    ("key", TaskOrder::Key),
    ("recently_updated", TaskOrder::RecentlyUpdated),
    ("recently_created", TaskOrder::RecentlyCreated),
    ("priority", TaskOrder::Priority),
    ("ready_first", TaskOrder::ReadyFirst),
    ("recently_started", TaskOrder::RecentlyStarted),
    ("recently_completed", TaskOrder::RecentlyCompleted),
];

impl TaskOrder {
    /// The order a query names (`key`, `recently_updated`, …: [`ORDER_NAMES`]).
    ///
    /// # Errors
    /// `Invalid` for any other name.
    pub fn named(name: &str) -> Result<Self> {
        ORDER_NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, order)| *order)
            .ok_or_else(|| {
                let names: Vec<&str> = ORDER_NAMES.iter().map(|(n, _)| *n).collect();
                Error::Invalid(format!("no such order: {name} ({})", names.join(", ")))
            })
    }

    /// Whether it orders by which tasks are ready, which the caller works out only then.
    #[must_use]
    pub fn needs_ready(self) -> bool {
        self == Self::ReadyFirst
    }

    /// `tasks` in this order, priorities ranked by `vocab`, `ready` the ready tasks' IDs. A task without the time it is
    /// ordered by comes after those with one; ties, and tasks without a number, keep their place.
    pub fn sort(self, tasks: &mut [&Task], vocab: &Vocabulary, ready: &HashSet<TaskId>) {
        let last = u64::MAX;
        let number = |t: &Task| t.number().unwrap_or(last);
        let newest = |at: Option<crate::Instant>| (at.is_none(), Reverse(at));
        match self {
            Self::Key => tasks.sort_by_key(|t| number(t)),
            Self::RecentlyUpdated => tasks.sort_by_key(|t| newest(t.updated_at())),
            Self::RecentlyCreated => tasks.sort_by_key(|t| newest(t.created_at())),
            Self::Priority => tasks.sort_by_key(|t| (t.priority_rank(vocab), number(t))),
            Self::ReadyFirst => tasks.sort_by_key(|t| {
                let is_ready = t.id().is_some_and(|id| ready.contains(id));
                (!is_ready, t.priority_rank(vocab), number(t))
            }),
            Self::RecentlyStarted => tasks.sort_by_key(|t| newest(t.started_at())),
            Self::RecentlyCompleted => tasks.sort_by_key(|t| newest(t.completed_at())),
        }
    }
}

/// How many tasks: a list's total, or how many come before a page.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    Hash,
    Serialize,
    Deserialize,
    specta::Type,
)]
#[serde(transparent)]
pub struct ListCount(u32);

impl ListCount {
    #[must_use]
    pub const fn new(count: u32) -> Self {
        Self(count)
    }

    /// The count of a list `len` long, as many as a count holds at most.
    #[must_use]
    pub fn of_len(len: usize) -> Self {
        Self(u32::try_from(len).unwrap_or(u32::MAX))
    }

    /// A count as a query gives it: a whole number, 0 or more.
    ///
    /// # Errors
    /// `Invalid` for anything else.
    pub fn parse(text: &str) -> Result<Self> {
        text.parse()
            .map(Self)
            .map_err(|_| Error::Invalid(format!("not a count of tasks: {text}")))
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// How many tasks a page holds at most: 1 to [`PageSize::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(transparent)]
pub struct PageSize(NonZeroU32);

impl PageSize {
    /// The most a page holds: a page is what a view shows, never the whole of a long list.
    pub const MAX: u32 = 1000;

    /// A page's size as a query gives it.
    ///
    /// # Errors
    /// `Invalid` for one that isn't a whole number from 1 to [`PageSize::MAX`].
    pub fn parse(text: &str) -> Result<Self> {
        text.parse::<u32>()
            .map_err(|_| Self::refused(text))
            .and_then(Self::new)
    }

    /// A page of `size` tasks.
    ///
    /// # Errors
    /// `Invalid` for 0 or more than [`PageSize::MAX`].
    pub fn new(size: u32) -> Result<Self> {
        NonZeroU32::new(size)
            .filter(|n| n.get() <= Self::MAX)
            .map(Self)
            .ok_or_else(|| Self::refused(&size.to_string()))
    }

    fn refused(text: &str) -> Error {
        Error::Invalid(format!("a page holds 1 to {} tasks, not {text}", Self::MAX))
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// Which part of a list is read: in an order (none, the store's), from a start, at most a size (none, to the end).
/// The default is the whole list as the store keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct TaskPage {
    pub order: Option<TaskOrder>,
    pub start: ListCount,
    pub size: Option<PageSize>,
}

impl TaskPage {
    /// `tasks` ordered (by `vocab` and the `ready` tasks, as [`TaskOrder::sort`]) and cut to the page, with how many
    /// there were before the cut.
    #[must_use]
    pub fn of<'a>(
        &self,
        mut tasks: Vec<&'a Task>,
        vocab: &Vocabulary,
        ready: &HashSet<TaskId>,
    ) -> (Vec<&'a Task>, ListCount) {
        let total = ListCount::of_len(tasks.len());
        if let Some(order) = self.order {
            order.sort(&mut tasks, vocab, ready);
        }
        let start = usize::try_from(self.start.get()).unwrap_or(usize::MAX);
        let size = self.size.map_or(usize::MAX, |s| {
            usize::try_from(s.get()).unwrap_or(usize::MAX)
        });
        (tasks.into_iter().skip(start).take(size).collect(), total)
    }
}

#[cfg(test)]
mod tests;
