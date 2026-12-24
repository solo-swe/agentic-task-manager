//! Which part of a list of tasks is read (ATM-1220): its order, where the page starts and how many it holds, so the
//! dashboard loads only what it shows. The list's total, before the page is cut, comes with it.

use std::cmp::Reverse;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Task};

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
}

impl TaskOrder {
    /// The order a query names (`key`, `recently_updated`, `recently_created`).
    ///
    /// # Errors
    /// `Invalid` for any other name.
    pub fn named(name: &str) -> Result<Self> {
        match name {
            "key" => Ok(Self::Key),
            "recently_updated" => Ok(Self::RecentlyUpdated),
            "recently_created" => Ok(Self::RecentlyCreated),
            other => Err(Error::Invalid(format!(
                "no such order: {other} (key, recently_updated or recently_created)"
            ))),
        }
    }

    /// `tasks` in this order. A task without the time it is ordered by comes after those with one; ties, and tasks
    /// without a number, keep their place.
    pub fn sort(self, tasks: &mut [&Task]) {
        let last = u64::MAX;
        match self {
            Self::Key => tasks.sort_by_key(|t| t.number().unwrap_or(last)),
            Self::RecentlyUpdated => {
                tasks.sort_by_key(|t| (t.updated_at().is_none(), Reverse(t.updated_at())));
            }
            Self::RecentlyCreated => {
                tasks.sort_by_key(|t| (t.created_at().is_none(), Reverse(t.created_at())));
            }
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
    /// `tasks` ordered and cut to the page, with how many there were before the cut.
    #[must_use]
    pub fn of<'a>(&self, mut tasks: Vec<&'a Task>) -> (Vec<&'a Task>, ListCount) {
        let total = ListCount::of_len(tasks.len());
        if let Some(order) = self.order {
            order.sort(&mut tasks);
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
