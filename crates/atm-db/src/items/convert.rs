//! atm's JSON values and sidedb's: a field's value is JSON in atm (a task, the meta), a [`Scalar`] or text in sidedb.
//! A number keeps its kind (an integer stays one), a list and an object are kept whole.

use serde_json::{Map, Number, Value};
use sidedb::Scalar;

/// A JSON value as sidedb keeps it.
#[must_use]
pub fn scalar_of(value: &Value) -> Scalar {
    match value {
        Value::Null => Scalar::Null,
        Value::Bool(b) => Scalar::Bool(*b),
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| Scalar::Float(n.as_f64().unwrap_or(0.0)), Scalar::Int),
        Value::String(s) => Scalar::String(s.clone()),
        Value::Array(items) => Scalar::List(items.iter().map(scalar_of).collect()),
        Value::Object(map) => {
            Scalar::Map(map.iter().map(|(k, v)| (k.clone(), scalar_of(v))).collect())
        }
    }
}

/// What sidedb keeps, as JSON again (a float that isn't finite, which JSON can't hold, as null).
#[must_use]
pub fn json_of(scalar: &Scalar) -> Value {
    match scalar {
        Scalar::Null => Value::Null,
        Scalar::Bool(b) => Value::Bool(*b),
        Scalar::Int(i) => Value::from(*i),
        Scalar::Float(f) => Number::from_f64(*f).map_or(Value::Null, Value::Number),
        Scalar::String(s) => Value::String(s.clone()),
        Scalar::List(items) => Value::Array(items.iter().map(json_of).collect()),
        Scalar::Map(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), json_of(v)))
                .collect::<Map<String, Value>>(),
        ),
    }
}

/// A field's value as read from an item, as JSON: a scalar as [`json_of`], text as a string, a list as an array and a
/// counter as a number.
#[must_use]
pub fn field_json(value: &sidedb::Value) -> Value {
    match value {
        sidedb::Value::Scalar(s) => json_of(s),
        sidedb::Value::Text(t) => Value::String(t.clone()),
        sidedb::Value::List(items) => Value::Array(items.iter().map(json_of).collect()),
        sidedb::Value::Counter(n) => Number::from_f64(*n).map_or(Value::Null, Value::Number),
    }
}

#[cfg(test)]
mod tests;
