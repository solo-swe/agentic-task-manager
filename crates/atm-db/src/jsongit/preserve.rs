//! What jsongit keeps of a file it writes again (ATM-1191): the records atm reads are plain typed structs, so what the
//! file holds that they don't read (a field another atm wrote, a value of the wrong type) is kept here, by comparing
//! three documents: the file as it was (`stored`), what the records read it as (`read`), and what they write now
//! (`written`).
//!
//! - Where `written` gives what `read` did, the file's value stays as it was, byte for byte: a field of the wrong type,
//!   a list with an element atm couldn't read, a record's fields in their order.
//! - A field the file has that the record doesn't give (unknown to this atm, or one it couldn't read) stays until the
//!   record sets it.
//! - A field the record gives that the file left out, while it is what reading gave it (a default), stays out.
//! - Fields the record gains are written after those the file had, in the record's order; a list's elements are paired
//!   by their `id`, or, without one, by being the same.

use std::collections::HashMap;

use atm_common::json_text::to_json;
use serde::Serialize;
use serde_json::{Map, Value};

/// The text of `written`, a document read from `stored` (none: a new file) as `read`, keeping what `stored` holds that
/// `read` didn't read.
pub(crate) fn preserved_text<T: Serialize + ?Sized>(
    stored: Option<&str>,
    read: &T,
    written: &T,
) -> String {
    let written = value_of(written);
    let document = match stored.and_then(|text| serde_json::from_str::<Value>(text).ok()) {
        Some(stored) => merged(stored, &value_of(read), written),
        None => written,
    };
    to_json(&document) + "\n"
}

fn value_of<T: Serialize + ?Sized>(record: &T) -> Value {
    serde_json::to_value(record).unwrap_or(Value::Null)
}

/// `stored` where `written` gives what `read` did, `written` where it doesn't, field by field and element by element.
fn merged(stored: Value, read: &Value, written: Value) -> Value {
    if written == *read {
        return stored;
    }
    match (stored, read, written) {
        (Value::Object(stored), Value::Object(read), Value::Object(written)) => {
            Value::Object(merged_fields(stored, read, written))
        }
        (Value::Array(stored), Value::Array(read), Value::Array(written)) => {
            Value::Array(merged_elements(stored, read, written))
        }
        (_, _, written) => written,
    }
}

fn merged_fields(
    stored: Map<String, Value>,
    read: &Map<String, Value>,
    mut written: Map<String, Value>,
) -> Map<String, Value> {
    let mut fields = Map::new();
    for (name, value) in stored {
        match (read.get(&name), written.shift_remove(&name)) {
            (Some(read), Some(written)) => {
                fields.insert(name, merged(value, read, written));
            }
            // Set now, where the record read nothing
            (None, Some(written)) => {
                fields.insert(name, written);
            }
            // Not read: kept as the file has it
            (None, None) => {
                fields.insert(name, value);
            }
            // Removed
            (Some(_), None) => {}
        }
    }
    for (name, value) in written {
        // A default the file left out stays out while it is that default
        if read.get(&name) != Some(&value) {
            fields.insert(name, value);
        }
    }
    fields
}

/// `written`'s elements, each paired with the one of `read` with its `id` (or, without one, the same one), and so with
/// the element of `stored` it was read from: only when `read` has an element for each of `stored`'s.
fn merged_elements(stored: Vec<Value>, read: &[Value], written: Vec<Value>) -> Vec<Value> {
    if stored.len() != read.len() {
        return written;
    }
    let by_id: HashMap<&str, usize> = read
        .iter()
        .enumerate()
        .filter_map(|(at, element)| Some((id_of(element)?, at)))
        .collect();
    let mut stored: Vec<Option<Value>> = stored.into_iter().map(Some).collect();
    written
        .into_iter()
        .map(|element| {
            let at = match id_of(&element) {
                Some(id) => by_id.get(id).copied(),
                None => (0..read.len()).find(|at| stored[*at].is_some() && read[*at] == element),
            };
            match at.and_then(|at| Some((stored[at].take()?, &read[at]))) {
                Some((stored, read)) => merged(stored, read, element),
                None => element,
            }
        })
        .collect()
}

fn id_of(element: &Value) -> Option<&str> {
    element.get("id").and_then(Value::as_str)
}

#[cfg(test)]
mod tests;
