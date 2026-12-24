use std::collections::BTreeMap;

use atm_common::clash::ClashValue;
use sidedb::Scalar;

use super::{scalar_of, value_of};

/// Each scalar is its value and back; null is none
#[test]
fn a_scalar_is_its_value_and_back() {
    let map = BTreeMap::from([("k".to_string(), Scalar::from("v"))]);
    for scalar in [
        Scalar::Bool(true),
        Scalar::Int(3),
        Scalar::Float(1.5),
        Scalar::from("text"),
        Scalar::List(vec![Scalar::from("a"), Scalar::Int(1)]),
        Scalar::Map(map),
    ] {
        let value = value_of(&scalar).expect("a value");
        assert_eq!(scalar_of(&value), scalar);
    }
    assert_eq!(value_of(&Scalar::Null), None);
    assert_eq!(
        value_of(&Scalar::from("text")),
        Some(ClashValue::Text("text".into()))
    );
}
