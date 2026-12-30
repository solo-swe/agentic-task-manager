use std::cmp::Ordering;

use crate::hlc::{FieldClocks, Hlc, ReplicaId};
use crate::{Instant, RecordFields};

/// A record whose fields carry clocks (ADR-022): two versions of it are merged by [`resolve`].
pub trait ClockedRecord: RecordFields {
    /// The fields that keep its clocks, which no field clock covers: the clocks themselves, and its deletion.
    const BOOKKEEPING: &'static [Self::Field];

    /// Its fields' clocks, for those written since clocks came.
    fn clocks(&self) -> Option<&FieldClocks>;

    /// Its fields' clocks become `clocks`.
    fn set_clocks(&mut self, clocks: FieldClocks);

    /// When it was deleted, if it was.
    fn deleted(&self) -> Option<&Hlc>;

    /// It was deleted `at`, or never.
    fn set_deleted(&mut self, at: Option<Hlc>);

    /// When it was last written as it says: the clock of a field written before clocks.
    fn written_at(&self) -> Option<Instant>;

    /// The clock of `field`: its own, or its record's `updated_at` for one written before clocks; none when it holds
    /// nothing and has no clock.
    fn field_clock(&self, field: Self::Field) -> Option<Hlc> {
        if let Some(clock) = self
            .clocks()
            .and_then(|clocks| clocks.of(Self::field_name(field)))
        {
            return Some(clock.clone());
        }
        (self.field_text(field) != "null").then(|| Hlc::before_clocks(self.written_at()))
    }

    /// The latest clock of its fields and its deletion.
    fn latest_clock(&self) -> Option<Hlc> {
        Self::FIELDS
            .iter()
            .filter(|field| !Self::BOOKKEEPING.contains(field))
            .filter_map(|field| self.field_clock(*field))
            .chain(self.deleted().cloned())
            .max()
    }

    /// `fields` changed now in `replica`: each gets the same clock, later than every clock it holds.
    fn stamp(&mut self, fields: &[Self::Field], now: Instant, replica: &ReplicaId) {
        let changed: Vec<Self::Field> = fields
            .iter()
            .copied()
            .filter(|field| !Self::BOOKKEEPING.contains(field))
            .collect();
        if changed.is_empty() {
            return;
        }
        let clock = Hlc::after(now, self.latest_clock().as_ref(), replica);
        let mut clocks = self.clocks().cloned().unwrap_or_default();
        for field in changed {
            clocks.set(Self::field_name(field), clock.clone());
        }
        self.set_clocks(clocks);
    }

    /// Whether it is deleted: its deletion is later than every change of its fields.
    fn is_deleted(&self) -> bool {
        self.deleted().is_some_and(|at| {
            Self::FIELDS
                .iter()
                .filter(|field| !Self::BOOKKEEPING.contains(field))
                .filter_map(|field| self.field_clock(*field))
                .all(|clock| clock < *at)
        })
    }
}

/// The one merge rule (ADR-022): two versions of a record made one, each field holding the value with the later clock,
/// a field one version holds and the other has no clock for kept, the later deletion kept. Equal clocks, possible only
/// for fields written before clocks, are settled by the values' canonical JSON, the greater winning. Commutative,
/// associative and idempotent: the clocks of fields written before clocks are written out in the result.
#[must_use]
pub fn resolve<T: ClockedRecord>(a: &T, b: &T) -> T {
    let mut merged = a.clone();
    let mut clocks = FieldClocks::default();
    for field in T::FIELDS
        .iter()
        .copied()
        .filter(|field| !T::BOOKKEEPING.contains(field))
    {
        let (clock, from_b) = match (a.field_clock(field), b.field_clock(field)) {
            (None, None) => continue,
            (Some(clock), None) => (clock, false),
            (None, Some(clock)) => (clock, true),
            (Some(of_a), Some(of_b)) => match of_a.cmp(&of_b) {
                Ordering::Less => (of_b, true),
                Ordering::Greater => (of_a, false),
                Ordering::Equal => {
                    let from_b = b.field_text(field) > a.field_text(field);
                    (of_a, from_b)
                }
            },
        };
        if from_b {
            merged.take_field(b, field);
        }
        clocks.set(T::field_name(field), clock);
    }
    merged.set_clocks(clocks);
    merged.set_deleted(a.deleted().max(b.deleted()).cloned());
    merged
}

#[cfg(test)]
mod tests;
