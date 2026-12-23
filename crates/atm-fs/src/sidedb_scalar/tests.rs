//! Typed values through sidedb's scalars and back: every kind of value comes back as it went, each kind as sidedb keeps
//! it, and what can't be read is refused.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sidedb::{Scalar, Value};

use super::*;

fn map(fields: &[(&str, Scalar)]) -> Scalar {
    Scalar::Map(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

fn text(t: &str) -> Scalar {
    Scalar::String(t.to_owned())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shape {
    Dot,
    Circle(f64),
    Pair(i64, i64),
    Box { wide: i64, high: i64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Record {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    count: u32,
    tags: Vec<String>,
    shapes: Vec<Shape>,
    named: BTreeMap<String, bool>,
    wrapped: Temperature,
    unit: (),
    byte: u8,
    letter: char,
    pair: (i8, f32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Temperature(i16);

fn record() -> Record {
    Record {
        id: "T-1".into(),
        note: None,
        count: 3,
        tags: vec!["a".into(), "b".into()],
        shapes: vec![
            Shape::Dot,
            Shape::Circle(1.5),
            Shape::Pair(1, 2),
            Shape::Box { wide: 2, high: 3 },
        ],
        named: BTreeMap::from([("yes".into(), true)]),
        wrapped: Temperature(-7),
        unit: (),
        byte: 9,
        letter: 'x',
        pair: (-1, 0.5),
    }
}

#[test]
fn a_typed_value_comes_back_as_it_went() {
    let scalar = to_scalar(&record()).unwrap();
    assert_eq!(from_scalar::<Record>(&scalar).unwrap(), record());
    let Scalar::Map(fields) = &scalar else {
        panic!("a struct is a map: {scalar:?}");
    };
    assert!(!fields.contains_key("note"), "a field skipped stays out");
    assert_eq!(fields["count"], Scalar::Int(3), "an integer stays one");
    assert_eq!(fields["wrapped"], Scalar::Int(-7), "a newtype is its value");
    assert_eq!(fields["unit"], Scalar::Null);
    assert_eq!(fields["letter"], text("x"));
    assert_eq!(
        fields["shapes"],
        Scalar::List(vec![
            text("dot"),
            map(&[("circle", Scalar::Float(1.5))]),
            map(&[("pair", Scalar::List(vec![Scalar::Int(1), Scalar::Int(2)]))]),
            map(&[(
                "box",
                map(&[("wide", Scalar::Int(2)), ("high", Scalar::Int(3))])
            )]),
        ]),
        "an enum's variant is its name, with its value an object of one field"
    );
}

#[test]
fn a_json_value_comes_back_as_it_went_each_number_of_its_kind() {
    let value = json!({"n": null, "b": true, "i": -3, "u": 7, "f": 1.5, "s": "x", "l": [1, "two"], "m": {"k": [false]}});
    let scalar = to_scalar(&value).unwrap();
    assert_eq!(from_scalar::<serde_json::Value>(&scalar).unwrap(), value);
    assert_eq!(to_scalar(&json!(2)).unwrap(), Scalar::Int(2));
    assert_eq!(to_scalar(&json!(2.0)).unwrap(), Scalar::Float(2.0));
    // Larger than an i64: kept as a float
    assert!(matches!(to_scalar(&u64::MAX).unwrap(), Scalar::Float(_)));
    assert_eq!(
        to_scalar(&b"ab"[..]).unwrap(),
        to_scalar(&[97, 98]).unwrap()
    );
}

#[test]
fn a_number_json_cant_hold_reads_as_nothing() {
    assert_eq!(
        from_scalar::<serde_json::Value>(&Scalar::Float(f64::NAN)).unwrap(),
        json!(null)
    );
    assert_eq!(
        from_scalar::<Option<f64>>(&Scalar::Null).unwrap(),
        None,
        "null is none"
    );
}

#[test]
fn a_maps_key_is_its_text_and_one_that_cant_be_a_key_is_refused() {
    assert_eq!(
        to_scalar(&BTreeMap::from([(1, "one")])).unwrap(),
        map(&[("1", text("one"))])
    );
    assert_eq!(
        to_scalar(&BTreeMap::from([(true, 1)])).unwrap(),
        map(&[("true", Scalar::Int(1))])
    );
    assert_eq!(
        to_scalar(&BTreeMap::from([((1, 2), 3)]))
            .unwrap_err()
            .to_string(),
        "a map's key must be a text or a number"
    );
}

#[test]
fn what_isnt_what_it_should_be_is_refused() {
    assert!(from_scalar::<u32>(&text("3")).is_err());
    assert!(from_scalar::<Shape>(&Scalar::Int(1)).is_err());
    assert!(
        from_scalar::<Shape>(&map(&[("dot", Scalar::Int(1))])).is_err(),
        "a unit variant holds no value"
    );
    assert!(
        from_scalar::<Shape>(&map(&[("dot", Scalar::Null), ("circle", Scalar::Null)])).is_err(),
        "a variant is one field"
    );
    assert!(
        from_scalar::<(i64,)>(&Scalar::List(vec![Scalar::Int(1), Scalar::Int(2)])).is_err(),
        "a list longer than wanted"
    );
}

#[test]
fn an_enums_variant_is_read_by_a_name_it_has() {
    assert_eq!(
        from_scalar::<Shape>(&map(&[("dot", Scalar::Null)])).unwrap(),
        Shape::Dot,
        "a unit variant with no value"
    );
    let unknown = from_scalar::<Shape>(&map(&[("square", Scalar::Int(1))])).unwrap_err();
    assert!(unknown.to_string().contains("square"), "{unknown}");
    assert!(from_scalar::<Shape>(&map(&[])).is_err(), "no variant");
}

/// Bytes, as a value that serializes as bytes has them
struct Bytes(&'static [u8]);

impl Serialize for Bytes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.0)
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Marker;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Point(u16, i64);

#[test]
fn each_kind_of_value_is_kept_as_sidedb_has_it() {
    assert_eq!(
        to_scalar(&Bytes(b"ab")).unwrap(),
        Scalar::List(vec![Scalar::Int(97), Scalar::Int(98)]),
        "bytes are a list of numbers"
    );
    assert_eq!(to_scalar(&None::<u8>).unwrap(), Scalar::Null);
    assert_eq!(to_scalar(&Marker).unwrap(), Scalar::Null);
    assert_eq!(from_scalar::<Marker>(&Scalar::Null).unwrap(), Marker);
    let point = to_scalar(&Point(3, -4)).unwrap();
    assert_eq!(point, Scalar::List(vec![Scalar::Int(3), Scalar::Int(-4)]));
    assert_eq!(from_scalar::<Point>(&point).unwrap(), Point(3, -4));
}

/// A refusal names what the value was: as an enum, or as a unit variant's value
#[test]
fn a_value_of_the_wrong_type_is_refused_naming_what_it_is() {
    let refused = from_scalar::<Shape>(&Scalar::Null).unwrap_err().to_string();
    assert!(refused.contains("unit value"), "{refused}");
    for (scalar, named) in [
        (Scalar::Bool(true), "boolean"),
        (Scalar::Int(1), "integer"),
        (Scalar::Float(1.5), "floating point"),
        (text("x"), "string"),
        (Scalar::List(Vec::new()), "sequence"),
        (map(&[("a", Scalar::Null)]), "map"),
    ] {
        let refused = from_scalar::<Shape>(&map(&[("dot", scalar)]))
            .unwrap_err()
            .to_string();
        assert!(refused.contains(named), "{named}: {refused}");
    }
}

#[test]
fn fields_read_in_their_order_into_a_typed_value() {
    let (id, count) = (text("T-2"), Scalar::Int(4));
    let read: BTreeMap<String, serde_json::Value> =
        from_fields([("id", &id), ("count", &count)]).unwrap();
    assert_eq!(read["id"], json!("T-2"));
    let ordered: serde_json::Map<String, serde_json::Value> =
        from_fields([("z", &id), ("a", &count)]).unwrap();
    assert_eq!(
        ordered.keys().collect::<Vec<_>>(),
        ["z", "a"],
        "in the order given"
    );
    assert!(from_fields::<Temperature>([("id", &id)]).is_err());
}

#[test]
fn a_fields_value_reads_as_a_scalar_by_its_type() {
    assert_eq!(field_scalar(&Value::Scalar(Scalar::Int(4))), Scalar::Int(4));
    assert_eq!(field_scalar(&Value::Text("words".into())), text("words"));
    assert_eq!(
        field_scalar(&Value::List(vec![text("a")])),
        Scalar::List(vec![text("a")])
    );
    assert_eq!(field_scalar(&Value::Counter(3.0)), Scalar::Float(3.0));
}
