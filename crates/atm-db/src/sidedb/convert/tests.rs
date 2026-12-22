//! JSON through sidedb's values and back: every kind of JSON value comes back as it went.

use serde_json::json;
use sidedb::{Scalar, Value};

use super::*;

#[test]
fn every_json_value_comes_back_as_it_went() {
    let value = json!({"n": null, "b": true, "i": -3, "u": 7, "f": 1.5, "s": "x", "l": [1, "two"], "m": {"k": [false]}});
    let scalar = scalar_of(&value);
    assert_eq!(json_of(&scalar), value);
    assert!(
        matches!(scalar_of(&json!(2)), Scalar::Int(2)),
        "an integer stays one"
    );
    assert!(matches!(scalar_of(&json!(2.0)), Scalar::Float(_)));
}

#[test]
fn a_number_json_cant_hold_reads_as_null() {
    assert_eq!(json_of(&Scalar::Float(f64::NAN)), json!(null));
    assert_eq!(field_json(&Value::Counter(f64::INFINITY)), json!(null));
    // Larger than an i64: kept as a float
    assert!(matches!(scalar_of(&json!(u64::MAX)), Scalar::Float(_)));
}

#[test]
fn a_fields_value_reads_as_json_by_its_type() {
    assert_eq!(field_json(&Value::Scalar(Scalar::Int(4))), json!(4));
    assert_eq!(field_json(&Value::Text("words".into())), json!("words"));
    assert_eq!(
        field_json(&Value::List(vec![Scalar::String("a".into())])),
        json!(["a"])
    );
    assert_eq!(field_json(&Value::Counter(3.0)), json!(3.0));
}
