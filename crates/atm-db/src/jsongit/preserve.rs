use std::collections::HashMap;

use atm_common::json_text::to_json;
use serde::Serialize;
use serde_json::{Map, Value};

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
            (None, Some(written)) => {
                fields.insert(name, written);
            }
            (None, None) => {
                fields.insert(name, value);
            }
            (Some(_), None) => {}
        }
    }
    for (name, value) in written {
        if read.get(&name) != Some(&value) {
            fields.insert(name, value);
        }
    }
    fields
}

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
