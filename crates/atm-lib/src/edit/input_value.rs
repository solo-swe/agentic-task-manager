//! A field of a new task as an entry gives it, before it is read into its type: a text, a list, null, or another
//! value kept as its JSON, which a refusal shows (`files 5: expected a text`).

use std::fmt;

use atm_common::quote::quoted;
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum InputValue {
    Null,
    Text(String),
    List(Vec<InputValue>),
    /// A number, a boolean or an object, as its JSON.
    Other(String),
}

impl InputValue {
    /// Its JSON.
    pub(super) fn json(&self) -> String {
        match self {
            Self::Null => "null".to_owned(),
            Self::Text(text) => json_text(text),
            Self::List(items) => format!(
                "[{}]",
                items.iter().map(Self::json).collect::<Vec<_>>().join(",")
            ),
            Self::Other(json) => json.clone(),
        }
    }

    /// As a refusal shows it: a text quoted, anything else as its JSON.
    pub(super) fn shown(&self) -> String {
        match self {
            Self::Text(text) => quoted(text),
            other => other.json(),
        }
    }
}

/// `text` as a JSON string.
fn json_text(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

impl<'de> Deserialize<'de> for InputValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(InputVisitor)
    }
}

struct InputVisitor;

impl<'de> Visitor<'de> for InputVisitor {
    type Value = InputValue;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<InputValue, E> {
        Ok(InputValue::Null)
    }

    fn visit_none<E>(self) -> Result<InputValue, E> {
        Ok(InputValue::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<InputValue, D::Error> {
        InputValue::deserialize(deserializer)
    }

    fn visit_bool<E>(self, value: bool) -> Result<InputValue, E> {
        Ok(InputValue::Other(value.to_string()))
    }

    fn visit_i64<E>(self, value: i64) -> Result<InputValue, E> {
        Ok(InputValue::Other(value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<InputValue, E> {
        Ok(InputValue::Other(value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<InputValue, E> {
        Ok(InputValue::Other(
            serde_json::to_string(&value).unwrap_or_else(|_| "null".to_owned()),
        ))
    }

    fn visit_str<E>(self, value: &str) -> Result<InputValue, E> {
        Ok(InputValue::Text(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<InputValue, E> {
        Ok(InputValue::Text(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<InputValue, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(InputValue::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<InputValue, A::Error> {
        let mut fields = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, InputValue>()? {
            fields.push(format!("{}:{}", json_text(&key), value.json()));
        }
        Ok(InputValue::Other(format!("{{{}}}", fields.join(","))))
    }
}

#[cfg(test)]
mod tests;
