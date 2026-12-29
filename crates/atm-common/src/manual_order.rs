use serde::{Deserialize, Serialize};

/// Where a record goes among its kind when they are put in order by hand, lowest first. A record without one keeps the
/// place it is stored in, which counts as its order.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize, specta::Type)]
#[serde(transparent)]
pub struct ManualOrder(f64);

/// A record its project puts in order by hand among its kind: a sprint or a release.
pub trait ManuallyOrdered {
    /// Where it goes among its kind; none: the place it is stored in.
    fn manual_order(&self) -> Option<ManualOrder>;
}

impl ManualOrder {
    #[must_use]
    pub fn new(order: f64) -> Self {
        Self(order)
    }

    #[must_use]
    pub fn value(self) -> f64 {
        self.0
    }

    /// The order of a record put among `records` right after the one at `after`: halfway between that record's order
    /// and the next one's, one past it at the end.
    #[must_use]
    pub fn after<T: ManuallyOrdered>(records: &[T], after: usize) -> Self {
        let order_at = |at: usize| order_of(records, at).value();
        let previous = order_at(after);
        Self(if after + 1 < records.len() {
            f64::midpoint(previous, order_at(after + 1))
        } else {
            previous + 1.0
        })
    }
}

/// The order that puts the record at `at` among `records` back in its place once it is taken out and made again (a
/// rename of a record named by its ID): between the records on either side of it, as they are ordered without it.
#[must_use]
pub fn order_keeping_place<T: ManuallyOrdered + Clone>(records: &[T], at: usize) -> ManualOrder {
    let rest: Vec<T> = records
        .iter()
        .enumerate()
        .filter(|(place, _)| *place != at)
        .map(|(_, record)| record.clone())
        .collect();
    match at.checked_sub(1) {
        Some(before) => ManualOrder::after(&rest, before),
        None => ManualOrder(order_of(&rest, 0).value() - 1.0),
    }
}

/// The order of the record at `at` among `records`: its own, else its place.
#[must_use]
pub fn order_of<T: ManuallyOrdered>(records: &[T], at: usize) -> ManualOrder {
    records
        .get(at)
        .and_then(ManuallyOrdered::manual_order)
        .unwrap_or_else(|| ManualOrder(f64::from(u32::try_from(at).unwrap_or(u32::MAX))))
}

/// Where among `records` a record of order `order` goes: before the first whose order is higher, at the end without
/// one.
#[must_use]
pub fn place_for<T: ManuallyOrdered>(records: &[T], order: Option<ManualOrder>) -> usize {
    let Some(order) = order else {
        return records.len();
    };
    (0..records.len())
        .find(|at| order_of(records, *at) > order)
        .unwrap_or(records.len())
}

#[cfg(test)]
mod tests;
