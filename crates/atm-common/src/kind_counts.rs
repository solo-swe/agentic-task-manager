//! How many of a set of tasks have each status kind: what a sprint's or a release's listing shows beside it. Served as
//! a map of the kinds some task has, in [`Kind::ALL`]'s order (`{"todo": 2, "done": 5}`); a kind no task has is left
//! out, so a set of no tasks is `{}`.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::Kind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KindCounts([usize; Kind::ALL.len()]);

/// The kind's place in [`Kind::ALL`].
fn place(kind: Kind) -> usize {
    match kind {
        Kind::Todo => 0,
        Kind::Active => 1,
        Kind::Review => 2,
        Kind::Blocked => 3,
        Kind::Done => 4,
        Kind::Skipped => 5,
    }
}

impl KindCounts {
    /// One more task of `kind`.
    pub fn add(&mut self, kind: Kind) {
        self.0[place(kind)] += 1;
    }

    /// `count` more tasks of `kind`: counts a store kept itself (the sidedb store's aggregates).
    pub fn add_count(&mut self, kind: Kind, count: usize) {
        self.0[place(kind)] += count;
    }

    /// How many tasks have `kind`.
    #[must_use]
    pub fn of(&self, kind: Kind) -> usize {
        self.0[place(kind)]
    }

    /// How many tasks were counted.
    #[must_use]
    pub fn total(&self) -> usize {
        self.0.iter().sum()
    }

    /// The kinds some task has, with how many, in [`Kind::ALL`]'s order.
    pub fn present(&self) -> impl Iterator<Item = (Kind, usize)> + '_ {
        Kind::ALL
            .into_iter()
            .map(|kind| (kind, self.of(kind)))
            .filter(|(_, n)| *n > 0)
    }
}

impl FromIterator<Kind> for KindCounts {
    fn from_iter<I: IntoIterator<Item = Kind>>(kinds: I) -> Self {
        let mut counts = Self::default();
        for kind in kinds {
            counts.add(kind);
        }
        counts
    }
}

impl Serialize for KindCounts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        for (kind, n) in self.present() {
            map.serialize_entry(kind.as_str(), &n)?;
        }
        map.end()
    }
}

#[cfg(test)]
mod tests;
