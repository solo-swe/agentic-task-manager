use std::cmp::{Ordering, Reverse};

use serde::Serialize;

use crate::hlc::{FieldClocks, Hlc, ReplicaId};
use crate::{Instant, RecordFields};

/// A record whose fields carry clocks (ADR-022): two versions of it are merged by [`resolve`].
pub trait ClockedRecord: RecordFields {
    /// The fields that keep its clocks, which no field clock covers: the clocks themselves, and its deletion.
    const BOOKKEEPING: &'static [Self::Field];

    /// The list fields that are only ever added to, each merged as a union whatever the clocks (ADR-022's amendment).
    const ADD_ONLY: &'static [Self::Field] = &[];

    /// `field`, one of `ADD_ONLY`, holds every item it or `other`'s holds, once, in an order that depends on neither
    /// version's ([`set_union`], [`dated_union`], [`interval_union`]).
    fn unite(&mut self, other: &Self, field: Self::Field);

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

    /// It is deleted now in `replica`: its deletion gets a clock later than every clock it holds.
    fn delete_at(&mut self, now: Instant, replica: &ReplicaId) {
        let clock = Hlc::after(now, self.latest_clock().as_ref(), replica);
        self.set_deleted(Some(clock));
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
/// a field one version holds and the other has no clock for kept, the later deletion kept while it is later than every
/// field's change (one earlier can't decide a later meeting, as field clocks only grow). Equal clocks, possible only
/// for fields written before clocks, are settled by the values' canonical JSON, the greater winning. A list only ever
/// added to (`ADD_ONLY`) holds the union of both, with the later clock. Commutative, associative and idempotent: the
/// clocks of fields written before clocks are written out in the result.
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
            (Some(of_a), Some(of_b)) => {
                let (text_a, text_b) = (a.field_text(field), b.field_text(field));
                if T::ADD_ONLY.contains(&field) && text_a != text_b {
                    merged.unite(b, field);
                    clocks.set(T::field_name(field), of_a.max(of_b));
                    continue;
                }
                let b_later = match of_a.cmp(&of_b) {
                    Ordering::Equal => text_b > text_a,
                    order => order == Ordering::Less,
                };
                (if b_later { of_b } else { of_a }, b_later)
            }
        };
        if from_b {
            merged.take_field(b, field);
        }
        clocks.set(T::field_name(field), clock);
    }
    merged.set_clocks(clocks);
    merged.set_deleted(a.deleted().max(b.deleted()).cloned());
    if !merged.is_deleted() {
        merged.set_deleted(None);
    }
    merged
}

/// [`resolve`] for two versions that both come from `base` (a merge of two branches): a field one of them still holds
/// as `base` does holds the other's value and clock, as it alone changed it, so a field written before clocks isn't
/// lost to the other version's later `updated_at`. A list only ever added to is still the union of both.
#[must_use]
pub fn resolve_from_base<T: ClockedRecord>(base: &T, a: &T, b: &T) -> T {
    let mut merged = resolve(a, b);
    let mut clocks = merged.clocks().cloned().unwrap_or_default();
    for field in T::FIELDS
        .iter()
        .copied()
        .filter(|field| !T::BOOKKEEPING.contains(field) && !T::ADD_ONLY.contains(field))
    {
        let changed = match (a.same_field(base, field), b.same_field(base, field)) {
            (true, false) => b,
            (false, true) => a,
            _ => continue,
        };
        merged.take_field(changed, field);
        match changed.field_clock(field) {
            Some(clock) => clocks.set(T::field_name(field), clock),
            None => clocks.remove(T::field_name(field)),
        }
    }
    merged.set_clocks(clocks);
    merged
}

fn canonical<T: Serialize>(item: &T) -> String {
    serde_json::to_string(item).unwrap_or_default()
}

fn both<T: Clone>(a: Option<&[T]>, b: Option<&[T]>) -> Vec<T> {
    a.into_iter().chain(b).flatten().cloned().collect()
}

/// Every item of `a` and `b` once, ordered by their canonical JSON (a task's commits, its related tasks).
#[must_use]
pub fn set_union<T: Serialize + Clone + PartialEq>(a: Option<&[T]>, b: Option<&[T]>) -> Vec<T> {
    let mut all = both(a, b);
    all.sort_by_cached_key(canonical);
    all.dedup();
    all
}

/// Every item of `a` and `b` once, ordered by `when` they were written, then their canonical JSON (a task's notes).
#[must_use]
pub fn dated_union<T: Serialize + Clone + PartialEq, K: Ord>(
    a: Option<&[T]>,
    b: Option<&[T]>,
    when: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut all = both(a, b);
    all.sort_by_cached_key(|item| (when(item), canonical(item)));
    all.dedup();
    all
}

/// The intervals of `a` and `b`, one per `start`, an `ended` one over one still open, else the greater canonical JSON,
/// ordered by start (a task's blocks, attempts, review rounds and sprint history).
#[must_use]
pub fn interval_union<T: Serialize + Clone, K: Ord>(
    a: Option<&[T]>,
    b: Option<&[T]>,
    start: impl Fn(&T) -> K,
    ended: impl Fn(&T) -> bool,
) -> Vec<T> {
    let mut all = both(a, b);
    all.sort_by_cached_key(|item| (start(item), Reverse(ended(item)), Reverse(canonical(item))));
    all.dedup_by(|later, kept| start(later) == start(kept));
    all
}

#[cfg(test)]
mod tests;
