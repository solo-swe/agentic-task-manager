use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use atm_common::hlc::Hlc;
use atm_common::merge_rule::{dated_union, interval_union};
use atm_common::task::{HistoryEntry, Note, TaskField};
use atm_common::{ClockedRecord, RecordFields, Task};
use atm_fs::sidedb::lines::ItemOp;
use atm_fs::sidedb::scalar::{from_scalar, to_scalar};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sidedb::Scalar;

use super::schema::{self, CLOCKS};

/// The end of a stamp's name, its field's before it: the field's value and its clock, written with it.
pub const STAMP_END: &str = "_stamp";
/// The end of the name of the list field an add-only list's new entries are pushed to, the list's before it.
pub const ADDED_END: &str = "_added";

const VALUE: &str = "v";
const CLOCK: &str = "at";

/// How a field's two versions from replicas apart are made one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldMerge {
    /// The value of the later stamp, which the stamp holds.
    LatestValue,
    /// sidedb's merge of the text, character by character: its stamp holds its clock alone.
    Text,
    /// Every entry either side added, once, by atm's union of the list (ADR-022's amendment): its stamp holds its clock
    /// alone.
    Entries(ListUnion),
}

/// Which of atm's unions (`atm_common::merge_rule`) an add-only list is made one by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListUnion {
    /// Notes: each once, ordered by when written (`dated_union`).
    Dated,
    /// Intervals: one per start, an ended one over one still open, ordered by start (`interval_union`).
    Intervals,
}

/// A task field with a clock, and the store's fields that keep it.
#[derive(Debug)]
pub struct StampedField {
    /// Its name in the task's clocks.
    pub clock_name: &'static str,
    /// Its field in the store.
    pub written: &'static str,
    /// Its stamp's field.
    pub stamp: String,
    /// The list field its new entries are pushed to, for an add-only list.
    pub added: Option<String>,
    pub merge: FieldMerge,
}

const LISTS_WITH_REMOVALS: [TaskField; 2] = [TaskField::Related, TaskField::Commits];

fn merge_of(field: TaskField, written: &str) -> FieldMerge {
    if Task::ADD_ONLY.contains(&field) && !LISTS_WITH_REMOVALS.contains(&field) {
        FieldMerge::Entries(match field {
            TaskField::Notes => ListUnion::Dated,
            _ => ListUnion::Intervals,
        })
    } else if schema::is_text(written) {
        FieldMerge::Text
    } else {
        FieldMerge::LatestValue
    }
}

/// Every task field with a clock: all but those that keep the clocks and the deletion.
pub static STAMPED: LazyLock<Vec<StampedField>> = LazyLock::new(|| {
    Task::FIELDS
        .iter()
        .filter(|field| !Task::BOOKKEEPING.contains(field))
        .map(|field| {
            let written = Task::written_name(*field);
            let merge = merge_of(*field, written);
            StampedField {
                clock_name: Task::field_name(*field),
                written,
                stamp: format!("{written}{STAMP_END}"),
                added: matches!(merge, FieldMerge::Entries(_))
                    .then(|| format!("{written}{ADDED_END}")),
                merge,
            }
        })
        .collect()
});

/// Whether `field` is one of the store's own fields that keep a task's stamps and pushed entries.
#[must_use]
pub fn is_bookkeeping(field: &str) -> bool {
    STAMPED
        .iter()
        .any(|f| f.stamp == field || f.added.as_deref() == Some(field))
}

/// The field a field of the store's stands for: a stamp's or a pushed list's field, else itself.
#[must_use]
pub fn field_shown(field: &str) -> &str {
    STAMPED
        .iter()
        .find(|f| f.stamp == field || f.added.as_deref() == Some(field))
        .map_or(field, |f| f.written)
}

/// The rule that keeps the later of two stamps written on replicas apart: the one whose clock no other's passes, a
/// clock's text sorting as the clocks do. As short as it can be, as sidedb compiles every rule whenever it opens the
/// database: a side that isn't a stamp fails it, and the clash it leaves is settled by the repair after the sync.
#[must_use]
pub fn stamp_rule() -> String {
    format!("values.filter(v, values.all(o, v.{CLOCK} >= o.{CLOCK}))[0]")
}

fn clock_of(stamp: &Scalar) -> Option<Hlc> {
    let Scalar::Map(stamp) = stamp else {
        return None;
    };
    match stamp.get(CLOCK)? {
        Scalar::String(text) => Hlc::parse(text),
        _ => None,
    }
}

/// A task's fields as the store writes them, `fields` its own and the store's: each field with a clock with its stamp
/// beside it, holding the field's value (but text and add-only lists, merged otherwise) and its clock; no clocks field.
pub fn put_stamps(task: &Task, fields: &mut BTreeMap<String, Scalar>) {
    fields.remove(CLOCKS);
    let Some(clocks) = task.clocks() else {
        return;
    };
    for field in STAMPED.iter() {
        let Some(clock) = clocks.of(field.clock_name) else {
            continue;
        };
        let mut stamp = BTreeMap::from([(CLOCK.to_owned(), Scalar::String(clock.ordered_text()))]);
        if field.merge == FieldMerge::LatestValue {
            stamp.insert(
                VALUE.to_owned(),
                fields.get(field.written).cloned().unwrap_or(Scalar::Null),
            );
        }
        fields.insert(field.stamp.clone(), Scalar::Map(stamp));
    }
}

fn typed_list<T: DeserializeOwned>(entries: &[Scalar]) -> Option<Vec<T>> {
    entries
        .iter()
        .map(|entry| from_scalar(entry).ok())
        .collect()
}

fn scalar_list<T: Serialize>(entries: &[T]) -> Option<Vec<Scalar>> {
    entries.iter().map(|entry| to_scalar(entry).ok()).collect()
}

/// An add-only list's entries, those it holds and those pushed, made one by atm's own union of that list
/// (`atm_common::merge_rule`, the same in every store); none when it holds every entry pushed, or an entry atm can't
/// read.
#[must_use]
pub fn united(held: &[Scalar], pushed: &[Scalar], union: ListUnion) -> Option<Vec<Scalar>> {
    if pushed.iter().all(|entry| held.contains(entry)) {
        return None;
    }
    match union {
        ListUnion::Dated => {
            let (held, pushed) = (typed_list::<Note>(held)?, typed_list::<Note>(pushed)?);
            scalar_list(&dated_union(Some(&held), Some(&pushed), Note::at))
        }
        ListUnion::Intervals => {
            let held = typed_list::<HistoryEntry>(held)?;
            let pushed = typed_list::<HistoryEntry>(pushed)?;
            scalar_list(&interval_union(
                Some(&held),
                Some(&pushed),
                HistoryEntry::from,
                |entry| entry.to().is_some(),
            ))
        }
    }
}

fn list(value: Option<&Scalar>) -> &[Scalar] {
    match value {
        Some(Scalar::List(entries)) => entries,
        _ => &[],
    }
}

fn clock_text(stamp: &Scalar) -> Option<&str> {
    match stamp {
        Scalar::Map(stamp) => match stamp.get(CLOCK)? {
            Scalar::String(text) => Some(text),
            _ => None,
        },
        _ => None,
    }
}

fn later_than_held(held: Option<&Scalar>, text: &str) -> bool {
    let Some(Scalar::String(held)) = held else {
        return true;
    };
    match (Hlc::parse(held), Hlc::parse(text)) {
        (Some(held), Some(stamped)) => held < stamped,
        (None, _) => true,
        (Some(_), None) => false,
    }
}

/// What atm reads of a task's stored fields in place of what they hold: its clocks, those of its stamps, or of its
/// clocks field where later (one written before stamps), and each add-only list with pushed entries, its entries with
/// those pushed. Nothing for fields that hold neither stamps nor pushed entries.
#[must_use]
pub fn read_in_place(fields: &BTreeMap<String, Scalar>) -> BTreeMap<String, Scalar> {
    let mut read = BTreeMap::new();
    let mut stamped_clocks = BTreeMap::new();
    for field in STAMPED.iter() {
        if let Some(text) = fields.get(&field.stamp).and_then(clock_text) {
            stamped_clocks.insert(field.clock_name, text);
        }
        if let (Some(added), FieldMerge::Entries(union)) = (&field.added, field.merge)
            && let Some(Scalar::List(pushed)) = fields.get(added)
            && let Some(entries) = united(list(fields.get(field.written)), pushed, union)
        {
            read.insert(field.written.to_owned(), Scalar::List(entries));
        }
    }
    if stamped_clocks.is_empty() {
        return read;
    }
    let mut clocks = match fields.get(CLOCKS) {
        Some(Scalar::Map(clocks)) => clocks.clone(),
        _ => BTreeMap::new(),
    };
    for (name, text) in stamped_clocks {
        if later_than_held(clocks.get(name), text) {
            clocks.insert(name.to_owned(), Scalar::String(text.to_owned()));
        }
    }
    read.insert(CLOCKS.to_owned(), Scalar::Map(clocks));
    read
}

/// The pushes that keep a task's new entries of each add-only list, `before` and `after` its lists as written (the
/// fields [`put_stamps`] leaves them in): each entry `after` holds and `before` doesn't, pushed to the list's added
/// field, which sidedb keeps from every replica.
#[must_use]
pub fn list_ops(
    before: &BTreeMap<String, Scalar>,
    after: &BTreeMap<String, Scalar>,
) -> Vec<ItemOp> {
    let mut ops = Vec::new();
    for field in STAMPED.iter() {
        let Some(added) = &field.added else {
            continue;
        };
        let (was, is) = (
            list(before.get(field.written)),
            list(after.get(field.written)),
        );
        ops.extend(
            is.iter()
                .filter(|entry| !was.contains(entry))
                .map(|entry| ItemOp::Push {
                    field: added.clone(),
                    value: entry.clone(),
                }),
        );
    }
    ops
}

/// The stamp a clash on a stamp is settled with: the side's whose clock is the latest; none when no side holds one.
#[must_use]
pub fn latest_stamp<'a>(sides: impl IntoIterator<Item = Option<&'a Scalar>>) -> Option<Scalar> {
    sides
        .into_iter()
        .flatten()
        .filter_map(|stamp| Some((clock_of(stamp)?, stamp)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, stamp)| stamp.clone())
}

/// Of the sides of a clash on a task's deletion, the latest: two clones deleting it at once keep the later clock.
#[must_use]
pub fn latest_deletion<'a>(sides: impl IntoIterator<Item = Option<&'a Scalar>>) -> Option<Scalar> {
    sides
        .into_iter()
        .flatten()
        .filter_map(|side| match side {
            Scalar::String(text) => Some((Hlc::parse(text)?, side)),
            _ => None,
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, side)| side.clone())
}

fn rewritten(field: &str, value: Scalar) -> Vec<ItemOp> {
    let mut ops = vec![ItemOp::Unset {
        field: field.to_owned(),
    }];
    let empty = value == Scalar::Null || value == Scalar::List(Vec::new());
    if !empty {
        ops.push(ItemOp::Set {
            field: field.to_owned(),
            value,
        });
    }
    ops
}

fn written_since_stamped(
    fields: &BTreeMap<String, Scalar>,
    field: &StampedField,
    stamped: &Hlc,
) -> bool {
    let Some(Scalar::Map(clocks)) = fields.get(CLOCKS) else {
        return false;
    };
    match clocks.get(field.clock_name) {
        Some(Scalar::String(text)) => Hlc::parse(text).is_some_and(|clock| clock > *stamped),
        _ => false,
    }
}

/// What makes a task's stored fields agree with its stamps after a sync, `clashing` the fields with a clash: a field
/// that differs from its stamp's value, or clashes, written from it; an add-only list that lacks an entry pushed, or
/// clashes, written whole. Unset first, as a field set to the value it holds writes nothing and keeps its clash. A
/// field whose clock in the clocks field is later than its stamp's was written by an atm from before stamps: it is
/// left as it is, and stamped when this atm next changes it.
#[must_use]
pub fn repair_ops(fields: &BTreeMap<String, Scalar>, clashing: &BTreeSet<String>) -> Vec<ItemOp> {
    let mut ops = Vec::new();
    for field in STAMPED.iter() {
        let held = fields.get(field.written).cloned().unwrap_or(Scalar::Null);
        let clashes = clashing.contains(field.written);
        let wanted = match field.merge {
            FieldMerge::LatestValue => match fields.get(&field.stamp) {
                Some(stamp @ Scalar::Map(parts)) => match clock_of(stamp) {
                    Some(stamped) if !written_since_stamped(fields, field, &stamped) => {
                        parts.get(VALUE).cloned().unwrap_or(Scalar::Null)
                    }
                    _ => continue,
                },
                _ => continue,
            },
            FieldMerge::Entries(union) => {
                let Some(Scalar::List(pushed)) = field.added.as_ref().and_then(|a| fields.get(a))
                else {
                    continue;
                };
                united(list(Some(&held)), pushed, union).map_or_else(|| held.clone(), Scalar::List)
            }
            FieldMerge::Text => continue,
        };
        let same = held == wanted || (held == Scalar::Null && wanted == Scalar::List(Vec::new()));
        if !same || clashes {
            ops.extend(rewritten(field.written, wanted));
        }
    }
    ops
}

#[cfg(test)]
mod tests;
